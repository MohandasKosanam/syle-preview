/* Compiled only into the independent accounting adapter. Never dereference a
   resource for a traced operation before checking its live identity. */
__declspec(dllimport) DWORD __stdcall GetEnvironmentVariableA(const char *, char *, DWORD);
static Resource *registry[65537];
static DWORD initialized[65537];
static DWORD collecting[65537];
static DWORD serial, pending, attempts;
typedef struct Loan {
    DWORD id, depth, parent, children, index;
    char kind;
    int traversal;
} Loan;
static Loan loans[65536];
static DWORD loan_count;
static int fail_allocation(void) {
    static char number[12];
    DWORD n = GetEnvironmentVariableA("SYLE_TEST_FAIL",number,sizeof(number)), target=0;
    if (n >= sizeof(number)) ExitProcess(90);
    for (DWORD i=0;i<n;++i) target=target*10+(DWORD)(number[i]-'0');
    return ++attempts==target;
}
static void trace(char kind, DWORD id) {
    static char line[12];
    line[0]='@'; line[1]=kind; line[10]='\n';
    for (int i=9;i>=2;--i) {line[i]=(char)('0'+id%10); id/=10;}
    if (write_all((DWORD)-12,line,11)) ExitProcess(91);
}
static DWORD identity(Resource *t) {
    DWORD id=serial;
    while (id && registry[id]!=t) --id;
    return id;
}
static int exclusive(char kind) {
    return kind=='X' || kind=='Y';
}
static DWORD latest(DWORD id, DWORD after, int exclusive_only) {
    for (DWORD at=loan_count; at>after; --at) {
        Loan *p=&loans[at-1];
        if (p->id==id && (!exclusive_only || exclusive(p->kind))) return at;
    }
    return 0;
}
static DWORD incoming(DWORD id, DWORD depth, int mutable) {
    for (DWORD at=loan_count; at; --at) {
        Loan *p=&loans[at-1];
        if (p->id!=id || p->depth+1!=depth) continue;
        if (mutable ? exclusive(p->kind) : p->kind=='B' || p->kind=='L') return at;
    }
    return 0;
}
static void event(char kind, Resource *t) {
    DWORD id=identity(t);
    if (kind=='A') {
        if (id || serial==65536) ExitProcess(92);
        id=++serial;
        registry[id]=t;
    }
    if (!id || pending) ExitProcess(93);
    DWORD active=latest(id,0,0);
    if (active && (kind=='M' || kind=='D')) ExitProcess(97);
    Loan *grant=active ? &loans[active-1] : 0;
    int shared=grant && (grant->kind=='B' || grant->kind=='L');
    if (kind=='T' && !shared) ExitProcess(97);
    if (kind=='I' && !shared && (!grant || grant->kind!='Q')) ExitProcess(97);
    if (kind=='N' && !shared && (!grant || !grant->traversal || !exclusive(grant->kind)))
        ExitProcess(97);
    if ((kind=='T' || kind=='V') && t->kind!=TEXT) ExitProcess(97);
    if (kind=='M' && (collecting[id] || t->pending_capacity ||
        (t->kind!=TEXT && initialized[id]!=t->length))) ExitProcess(97);
    if (kind=='K') {
        if (!collecting[id] || t->pending_capacity || initialized[id]!=t->length) ExitProcess(97);
        collecting[id]=0;
    }
    if (kind=='W' && (!grant || (grant->kind!='Q' &&
        (grant->kind!='P' || active!=loan_count)))) ExitProcess(97);
    trace(kind,id);
    if (kind=='D') pending=id;
}
static void check_array(Resource *array, int complete) {
    DWORD id=identity(array);
    if (!id || array->kind==TEXT || collecting[id] || array->pending_capacity ||
        (complete && initialized[id]!=array->length)) ExitProcess(97);
}
static void record_collect_start(Resource *array, DWORD capacity) {
    DWORD id=identity(array);
    if (!id || collecting[id] || initialized[id] || array->length ||
        array->pending_capacity!=capacity+1) ExitProcess(97);
    collecting[id]=capacity+1;
}
static void record_initialization(Resource *array, DWORD index) {
    DWORD id=identity(array);
    if (!id || array->kind==TEXT || index!=initialized[id] ||
        (collecting[id] && (index+1!=array->length || index+1>=collecting[id])))
        ExitProcess(97);
    ++initialized[id];
    event('J',array);
}
int syle_loan(Resource *t, int mode, DWORD depth) {
    DWORD id=identity(t), parent=0;
    int traversal=mode & 8;
    mode &= ~8;
    char kind;
    if (!id || pending || loan_count==65536 || collecting[id] || t->pending_capacity) ExitProcess(98);
    if (traversal && mode!=0 && mode!=1 && mode!=3 && mode!=4 && mode!=5) ExitProcess(98);
    if (traversal || mode>=3) check_array(t, 1);
    DWORD active=latest(id,0,0);
    if (active) {
        Loan *grant=&loans[active-1];
        if (grant->kind=='Q' || (grant->traversal && exclusive(grant->kind))) ExitProcess(98);
    }
    switch (mode) {
    case 0: /* Owner shared access, compatible with its indexed reservation. */
        if (latest(id,0,1)) ExitProcess(98);
        kind='B';
        break;
    case 1:
        if (!incoming(id,depth,0)) ExitProcess(98);
        kind='L';
        break;
    case 2: /* Owner indexed reservation. */
    case 3: /* Owner exclusive loan. */
        if (latest(id,0,0)) ExitProcess(98);
        kind=mode==2 ? 'P' : 'X';
        break;
    case 4: /* Exclusive reborrow. */
    case 5: /* Shared reborrow from exclusive access. */
    case 6: /* Indexed reservation through the incoming exclusive grant. */
        parent=incoming(id,depth,1);
        if (!parent || latest(id,parent,mode==5)) ExitProcess(98);
        kind=mode==4 ? 'Y' : mode==5 ? 'L' : 'P';
        if (kind=='P') parent=0; /* Reservation permits a shared read of the same slot. */
        break;
    default: ExitProcess(98);
    }
    if (parent && loans[parent-1].children++==0) trace('S',id);
    Loan *at=&loans[loan_count++];
    at->id=id;
    at->depth=depth;
    at->parent=parent;
    at->children=0;
    at->kind=kind;
    at->traversal=traversal;
    trace(kind,id);
    if (traversal) trace('H',id);
    return 0;
}
int syle_element_loan(Resource *array, I64 index, DWORD depth) {
    check_array(array, 1);
    DWORD id=identity(array), parent=latest(id,0,0);
    if (!parent || pending || loan_count==65536 || index<0 || (U64)index>=array->length)
        ExitProcess(98);
    Loan *traversal=&loans[parent-1];
    if (!traversal->traversal || !exclusive(traversal->kind) ||
        traversal->depth!=depth || traversal->children) ExitProcess(98);
    traversal->children=1;
    Loan *child=&loans[loan_count++];
    child->id=id;
    child->depth=depth;
    child->parent=parent;
    child->children=0;
    child->index=(DWORD)index;
    child->kind='Q';
    child->traversal=0;
    trace('Q',id);
    trace('j',child->index);
    return 0;
}
static void check_element_position(Resource *array, I64 index) {
    DWORD active=latest(identity(array),0,0);
    if (active) {
        Loan *grant=&loans[active-1];
        if (grant->kind=='Q' && index!=(I64)grant->index) ExitProcess(97);
    }
}
static void end_loans(DWORD count, int resume) {
    if (count>loan_count) ExitProcess(99);
    while (count--) {
        Loan *at=&loans[--loan_count];
        if (at->children) ExitProcess(99);
        trace('E',at->id);
        if (at->parent) {
            Loan *parent=&loans[at->parent-1];
            if (!parent->children) ExitProcess(99);
            if (--parent->children==0 && resume && at->kind!='Q') trace('U',at->id);
        }
    }
}
int syle_end_loans(DWORD count) {
    end_loans(count,1);
    return 0;
}
static void freed(void) {
    if (!pending) ExitProcess(94);
    registry[pending]=0;
    collecting[pending]=0;
    trace('F',pending);
    pending=0;
}
static void finished(void) {
    if (head || pending || loan_count) ExitProcess(95);
    for (DWORD i=1;i<=serial;++i) if (registry[i]) ExitProcess(96);
    trace('Z',serial);
}
