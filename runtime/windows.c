/* Win32 byte-stream adapter. All language control flow is in the generated object. */
typedef unsigned long DWORD;
typedef unsigned long long U64;
typedef long long I64;
__declspec(dllimport) void * __stdcall GetStdHandle(DWORD);
__declspec(dllimport) int __stdcall WriteFile(void *, const void *, DWORD, DWORD *, void *);
__declspec(dllimport) int __stdcall ReadFile(void *, void *, DWORD, DWORD *, void *);
__declspec(dllimport) int __stdcall GetConsoleMode(void *, DWORD *);
__declspec(dllimport) int __stdcall ReadConsoleW(void *, void *, DWORD, DWORD *, void *);
__declspec(dllimport) DWORD __stdcall GetLastError(void);
__declspec(dllimport) __declspec(noreturn) void __stdcall ExitProcess(DWORD);
extern int syle_result(I64 *);

static int write_all(DWORD which, const char *bytes, DWORD size) {
    void *stream = GetStdHandle(which);
    while (size) {
        DWORD written = 0;
        if (!WriteFile(stream, bytes, size, &written, 0) || !written || written > size) return 4;
        bytes += written;
        size -= written;
    }
    return 0;
}

int syle_write_bytes(const char *bytes, DWORD size) {
    return write_all((DWORD)-11, bytes, size);
}

int syle_display_bool(int value) {
    return value ? syle_write_bytes("true\n", 5) : syle_write_bytes("false\n", 6);
}

int syle_write_bool(int value) {
    return value ? syle_write_bytes("true", 4) : syle_write_bytes("false", 5);
}

static int write_int(I64 value, int newline) {
    static char buf[22];
    char *at = buf + sizeof(buf);
    if (newline) *--at = '\n';
    U64 magnitude = value < 0 ? 0ULL - (U64)value : (U64)value;
    do {
        *--at = (char)('0' + magnitude % 10);
        magnitude /= 10;
    } while (magnitude);
    if (value < 0) *--at = '-';
    return syle_write_bytes(at, (DWORD)(buf + sizeof(buf) - at));
}

int syle_display_int(I64 value) { return write_int(value, 1); }

int syle_write_int(I64 value) { return write_int(value, 0); }

static void *console_input;
static int (*wide_input_byte)(void);
static void (*close_files)(void);

static int read_error(void) {
    DWORD error = GetLastError();
    /* Broken anonymous pipes and end-of-file handles report ordinary EOF. */
    return error == 109 || error == 38 ? -1 : -2;
}

static int next_file_byte(void) {
    static unsigned char buffer[512];
    static DWORD pos, count;
    if (pos == count) {
        pos = count = 0;
        if (!ReadFile(GetStdHandle((DWORD)-10), buffer, sizeof(buffer), &count, 0)) return read_error();
        if (!count) return -1;
    }
    return buffer[pos++];
}

static int next_console_unit(void) {
    static unsigned short units[256];
    static DWORD pos, count;
    if (pos == count) {
        pos = count = 0;
        if (!ReadConsoleW(console_input, units, sizeof(units) / sizeof(units[0]), &count, 0)) {
            return read_error();
        }
        if (!count) return -1;
    }
    return units[pos++];
}

static int next_console_byte(void) {
    static unsigned char encoded[4];
    static DWORD pos, count;
    enum { NO_PENDING_UNIT = -3 };
    static int pending = NO_PENDING_UNIT;
    if (pos < count) return encoded[pos++];
    int scalar = pending == NO_PENDING_UNIT ? next_console_unit() : pending;
    pending = NO_PENDING_UNIT;
    if (scalar < 0x80) return scalar;
    if (scalar >= 0xd800 && scalar <= 0xdbff) {
        int low = next_console_unit();
        if (low == -2) return low;
        if (low < 0xdc00 || low > 0xdfff) {
            /* Signal invalid UTF-8 without consuming a following unit, LF or EOF. */
            pending = low;
            return 0xff;
        }
        scalar = 0x10000 + ((scalar - 0xd800) << 10) + (low - 0xdc00);
    } else if (scalar >= 0xdc00 && scalar <= 0xdfff) {
        return 0xff;
    }
    unsigned value = (unsigned)scalar;
    if (value < 0x800U) {
        count = 2;
        encoded[0] = (unsigned char)(0xc0U | (value >> 6));
    } else if (value < 0x10000U) {
        count = 3;
        encoded[0] = (unsigned char)(0xe0U | (value >> 12));
    } else {
        count = 4;
        encoded[0] = (unsigned char)(0xf0U | (value >> 18));
    }
    for (DWORD at = count - 1; at; --at) {
        encoded[at] = (unsigned char)(0x80U | (value & 0x3fU));
        value >>= 6;
    }
    pos = 1;
    return encoded[0];
}

int syle_enable_console_input(void) {
    void *stream = GetStdHandle((DWORD)-10);
    DWORD mode;
    if (GetConsoleMode(stream, &mode)) {
        console_input = stream;
        wide_input_byte = next_console_byte;
    }
    return 0;
}

/* Only the opt-in initializer references the wide console adapter. */
static int next_byte(void) {
    return wide_input_byte ? wide_input_byte() : next_file_byte();
}

int syle_read_int(I64 *result) {
    static unsigned char line[4096];
    DWORD size = 0, at = 0;
    int negative = 0;
    U64 magnitude = 0;
    for (;;) {
        int c = next_byte();
        if (c == -2) return 4;
        if (c == -1 || c == '\n') break;
        if (c == '\r') {
            c = next_byte();
            if (c == -2) return 4;
            if (c != '\n') return 3;
            break;
        }
        if (size == sizeof(line)) return 3;
        line[size++] = (unsigned char)c;
    }
    while (at < size && (line[at] == ' ' || line[at] == '\t')) ++at;
    while (at < size && (line[size-1] == ' ' || line[size-1] == '\t')) --size;
    if (at < size && (line[at] == '+' || line[at] == '-')) negative = line[at++] == '-';
    if (at == size) return 3;
    const U64 limit = 0x7fffffffffffffffULL + (U64)negative;
    while (at < size) {
        unsigned digit = (unsigned)line[at++] - (unsigned)'0';
        if (digit > 9 || magnitude > (limit - digit) / 10) return 3;
        magnitude = magnitude * 10 + digit;
    }
    /* Subtract one before conversion so the negative minimum needs no out-of-range cast. */
    *result = negative && magnitude ? -(I64)(magnitude - 1) - 1 : (I64)magnitude;
    return 0;
}

/* Each allocation is also its cleanup record. Higher ranks precede lower
   ranks, newest installation first within a rank. No tracing or refcounts. */
__declspec(dllimport) void * __stdcall GetProcessHeap(void);
__declspec(dllimport) void * __stdcall HeapAlloc(void *, DWORD, U64);
__declspec(dllimport) int __stdcall HeapFree(void *, DWORD, void *);
enum { TEXT, ARRAY_INT, ARRAY_BOOL };
typedef struct Resource {
    struct Resource *prev, *next;
    DWORD rank, length, kind, pending_capacity;
} Resource;
typedef char ResourceHeaderMustBe32Bytes[sizeof(Resource) == 32 ? 1 : -1];
static Resource *head;
#ifdef SYLE_ACCOUNT
#include "../tests/support/account.h"
#else
#define event(kind,t) ((void)0)
#define fail_allocation() 0
#define finished() ((void)0)
#endif

static void unlink_resource(Resource *t) {
    if (t->prev) t->prev->next = t->next;
    else head = t->next;
    if (t->next) t->next->prev = t->prev;
}

static void install(Resource *t, DWORD rank) {
    Resource *prev = 0, *next = head;
    while (next && next->rank > rank) {
        prev = next;
        next = next->next;
    }
    t->rank = rank;
    t->prev = prev;
    t->next = next;
    if (prev) prev->next = t;
    else head = t;
    if (next) next->prev = t;
}

#define MAX_TEXT_BYTES 65536UL
#define MAX_ARRAY_ELEMENTS 4096UL

static Resource *allocate_resource(DWORD kind, DWORD length, U64 bytes, DWORD rank) {
    if (fail_allocation()) return 0;
    void *heap = GetProcessHeap();
    if (!heap) return 0;
    Resource *t = (Resource *)HeapAlloc(heap, 0, sizeof(Resource) + bytes);
    if (!t) return 0;
    t->kind = kind;
    t->length = length;
    t->pending_capacity = 0;
    install(t, rank);
    event('A',t);
#ifdef SYLE_DETAIL
    trace(kind == TEXT ? 't' : kind == ARRAY_INT ? 'i' : 'b',
          (DWORD)(sizeof(Resource) + bytes));
#endif
    return t;
}

static void copy_bytes(volatile char *dest, const char *source, DWORD size) {
    /* A bounded byte copy keeps the freestanding adapter independent of CRT memcpy. */
    for (DWORD i = 0; i < size; ++i) dest[i] = source[i];
}

int syle_create(I64 *out, const char *bytes, DWORD size, DWORD rank) {
    if (size > MAX_TEXT_BYTES) return 8;
    Resource *t = allocate_resource(TEXT, size, size, rank);
    if (!t) return 6;
    copy_bytes((char *)(t + 1), bytes, size);
    *out = (I64)t;
    return 0;
}

int syle_byte_length(I64 *out, Resource *value) {
    event('T',value);
    *out = value->length;
    return 0;
}

int syle_text_equals(unsigned char *out, Resource *first, Resource *second) {
    event('T',first);
    event('T',second);
    *out = 0;
    if (first->length != second->length) return 0;
    const unsigned char *left = (const unsigned char *)(first + 1);
    const unsigned char *right = (const unsigned char *)(second + 1);
    for (DWORD i = 0; i < first->length; ++i) {
        if (left[i] != right[i]) return 0;
    }
    *out = 1;
    return 0;
}

int syle_concat(I64 *out, Resource *first, Resource *second, DWORD rank) {
    event('T',first);
    event('T',second);
    U64 size = (U64)first->length + second->length;
    if (size > MAX_TEXT_BYTES) return 8;
    Resource *value = allocate_resource(TEXT, (DWORD)size, size, rank);
    if (!value) return 6;
    char *bytes = (char *)(value + 1);
    copy_bytes(bytes, (const char *)(first + 1), first->length);
    copy_bytes(bytes + first->length, (const char *)(second + 1), second->length);
    *out = (I64)value;
    return 0;
}

int syle_clone_text(I64 *out, Resource *value, DWORD rank) {
    event('T',value);
    return syle_create(out, (const char *)(value + 1), value->length, rank);
}

/* Native tagged results use an I8 at offset 0 and an I64 at offset 8. */
typedef struct TaggedResult {
    unsigned char tag;
    I64 payload;
} TaggedResult;
typedef TaggedResult TextOptionInt;
typedef TaggedResult ConsoleResult;
typedef char TaggedResultMustBeTwoLanes[
    sizeof(TaggedResult) == 16 && __alignof(TaggedResult) == 8 ? 1 : -1];

/* Text is already validated and immutable. A leading byte gives the width,
   and a backwards walk from a scalar boundary crosses at most three continuations. */
static int utf8_leading(unsigned char byte) {
    return (byte & 0xc0U) != 0x80U;
}

static DWORD utf8_width(unsigned char leading) {
    if (leading < 0x80U) return 1;
    if (leading < 0xe0U) return 2;
    if (leading < 0xf0U) return 3;
    return 4;
}

enum { READ_INT, READ_BOOL, READ_TEXT };
enum { INVALID_VALUE = 1, MISSING_RECORD, OUT_OF_RANGE, OVERSIZED_RECORD, INVALID_UTF8 };
#define MAX_SCALAR_INPUT_BYTES 4096UL

static int valid_utf8(const unsigned char *bytes, DWORD size) {
    for (DWORD at = 0; at < size;) {
        unsigned char first = bytes[at++];
        if (first < 0x80U) continue;
        if (first < 0xc2U || first > 0xf4U) return 0;
        DWORD remaining = utf8_width(first) - 1;
        if (remaining > size - at) return 0;
        unsigned char second = bytes[at];
        if ((first == 0xe0U && second < 0xa0U) ||
            (first == 0xedU && second > 0x9fU) ||
            (first == 0xf0U && second < 0x90U) ||
            (first == 0xf4U && second > 0x8fU)) return 0;
        while (remaining--) {
            if ((bytes[at++] & 0xc0U) != 0x80U) return 0;
        }
    }
    return 1;
}

static int typed_int(const unsigned char *bytes, DWORD size, I64 *out) {
    DWORD at = 0;
    while (at < size && (bytes[at] == ' ' || bytes[at] == '\t')) ++at;
    while (at < size && (bytes[size - 1] == ' ' || bytes[size - 1] == '\t')) --size;
    int negative = 0;
    if (at < size && (bytes[at] == '+' || bytes[at] == '-')) negative = bytes[at++] == '-';
    if (at == size) return INVALID_VALUE;

    const U64 limit = 0x7fffffffffffffffULL + (U64)negative;
    U64 magnitude = 0;
    int out_of_range = 0;
    while (at < size) {
        unsigned digit = (unsigned)bytes[at++] - (unsigned)'0';
        if (digit > 9) return INVALID_VALUE;
        if (!out_of_range) {
            if (magnitude > (limit - digit) / 10) out_of_range = 1;
            else magnitude = magnitude * 10 + digit;
        }
    }
    if (out_of_range) return OUT_OF_RANGE;
    *out = negative && magnitude ? -(I64)(magnitude - 1) - 1 : (I64)magnitude;
    return 0;
}

static int typed_bool(const unsigned char *bytes, DWORD size, I64 *out) {
    if (size == 4 && bytes[0] == 't' && bytes[1] == 'r' && bytes[2] == 'u' && bytes[3] == 'e') {
        *out = 1;
        return 0;
    }
    if (size == 5 && bytes[0] == 'f' && bytes[1] == 'a' && bytes[2] == 'l' &&
        bytes[3] == 's' && bytes[4] == 'e') {
        *out = 0;
        return 0;
    }
    return INVALID_VALUE;
}

/* Give the linker an independently discardable data section for legacy-only images. */
__declspec(selectany) unsigned char syle_typed_input_buffer[MAX_TEXT_BYTES + 1] = {0};

int syle_read_typed(ConsoleResult *out, DWORD kind, DWORD required, DWORD rank) {
    unsigned char *line = syle_typed_input_buffer;
    const DWORD limit = kind == READ_TEXT ? MAX_TEXT_BYTES : MAX_SCALAR_INPUT_BYTES;
    int byte;
    DWORD size = 0;
    while ((byte = next_byte()) >= 0 && byte != '\n') {
        /* Keep room for a terminal CR. Saturate the length while draining overflow. */
        if (size <= limit) line[size++] = (unsigned char)byte;
        else size = limit + 2;
    }
    if (byte == -2) return 4;
    if (byte == '\n' && size && size <= limit + 1 && line[size - 1] == '\r') --size;

    int error = 0;
    I64 payload = 0;
    if (size > limit) error = OVERSIZED_RECORD;
    else if (!size && byte == -1) error = MISSING_RECORD;
    else if (!valid_utf8(line, size)) error = INVALID_UTF8;
    else if (kind == READ_INT) error = typed_int(line, size, &payload);
    else if (kind == READ_BOOL) error = typed_bool(line, size, &payload);
    else {
        int status = syle_create(&payload, (const char *)line, size, rank);
        if (status) return status;
    }
    if (error && required) return 3;
    out->tag = (unsigned char)(error == 0);
    out->payload = error ? error : payload;
    return 0;
}

static DWORD previous_utf8_start(const unsigned char *bytes, DWORD end) {
    do {
        --end;
    } while (end && !utf8_leading(bytes[end]));
    return end;
}

int syle_scalar_length(I64 *out, Resource *value) {
    event('T',value);
    const unsigned char *bytes = (const unsigned char *)(value + 1);
    DWORD scalars = 0;
    for (DWORD at = 0; at < value->length; ++at) {
        scalars += (DWORD)utf8_leading(bytes[at]);
    }
    *out = scalars;
    return 0;
}

int syle_code_point_at(TextOptionInt *out, Resource *value, I64 index) {
    event('T',value);
    out->tag = 0;
    out->payload = 0;
    if (index < 0 || (U64)index >= value->length) return 0;
    const unsigned char *bytes = (const unsigned char *)(value + 1);
    for (DWORD at = 0; at < value->length;) {
        DWORD width = utf8_width(bytes[at]);
        if (index-- == 0) {
            unsigned scalar = width == 1 ? bytes[at] : bytes[at] & (0x7fU >> width);
            for (DWORD byte = 1; byte < width; ++byte) {
                scalar = (scalar << 6) | (bytes[at + byte] & 0x3fU);
            }
            out->tag = 1;
            out->payload = scalar;
            return 0;
        }
        at += width;
    }
    return 0;
}

int syle_reverse_text(I64 *out, Resource *value, DWORD rank) {
    event('T',value);
    Resource *reversed = allocate_resource(TEXT, value->length, value->length, rank);
    if (!reversed) return 6;
    const unsigned char *bytes = (const unsigned char *)(value + 1);
    char *dest = (char *)(reversed + 1);
    DWORD end = value->length;
    while (end) {
        DWORD start = previous_utf8_start(bytes, end);
        DWORD width = end - start;
        copy_bytes(dest, (const char *)(bytes + start), width);
        dest += width;
        end = start;
    }
    *out = (I64)reversed;
    return 0;
}

/* KMP keeps proper-prefix lengths, at most 65,535. This synchronous adapter
   never calls back into Syle during a search, so calls can reuse one table.
   Each indexed entry is filled before use, and none survives as language state.
   Each fallback strictly lowers the match length, which grows at most once per
   input byte. There are at most two byte comparisons per input byte amortized. */
static unsigned short search_prefixes[MAX_TEXT_BYTES];
typedef char SearchTableMustBe128KiB[sizeof(search_prefixes) == 131072 ? 1 : -1];

static DWORD match_byte(const unsigned char *pattern, DWORD matched, unsigned char byte,
                        DWORD *comparisons) {
#ifndef SYLE_DETAIL
    (void)comparisons;
#endif
    for (;;) {
#ifdef SYLE_DETAIL
        ++*comparisons;
#endif
        if (pattern[matched] == byte) return matched + 1;
        if (!matched) return 0;
        matched = search_prefixes[matched - 1];
    }
}

int syle_text_index_of(TextOptionInt *out, Resource *value, Resource *pattern) {
    event('T',value);
    event('T',pattern);
    out->tag = (unsigned char)(pattern->length == 0);
    out->payload = 0;
    DWORD comparisons = 0;
    if (pattern->length && pattern->length <= value->length) {
        const unsigned char *text = (const unsigned char *)(value + 1);
        const unsigned char *needle = (const unsigned char *)(pattern + 1);
        DWORD matched = 0, pattern_scalars = 1;
        search_prefixes[0] = 0;
        for (DWORD at = 1; at < pattern->length; ++at) {
            matched = match_byte(needle, matched, needle[at], &comparisons);
            search_prefixes[at] = (unsigned short)matched;
            pattern_scalars += (DWORD)utf8_leading(needle[at]);
        }
        matched = 0;
        DWORD scanned_scalars = 0;
        for (DWORD at = 0; at < value->length; ++at) {
            scanned_scalars += (DWORD)utf8_leading(text[at]);
            matched = match_byte(needle, matched, text[at], &comparisons);
            if (matched == pattern->length) {
                /* A valid UTF-8 pattern begins at a leading byte and consumes
                   complete scalars. Subtract them to get the starting index. */
                out->tag = 1;
                out->payload = scanned_scalars - pattern_scalars;
                break;
            }
        }
    }
#ifdef SYLE_DETAIL
    trace('q',comparisons);
#endif
    return 0;
}

int syle_is_palindrome(unsigned char *out, Resource *value) {
    event('T',value);
    const unsigned char *bytes = (const unsigned char *)(value + 1);
    DWORD left = 0, right = value->length;
    *out = 0;
    while (left < right) {
        DWORD start = previous_utf8_start(bytes, right);
        if (left == start) break;
        DWORD width = right - start;
        if (utf8_width(bytes[left]) != width) return 0;
        for (DWORD byte = 0; byte < width; ++byte) {
            if (bytes[left + byte] != bytes[start + byte]) return 0;
        }
        left += width;
        right = start;
    }
    *out = 1;
    return 0;
}

static Resource *allocate_array(DWORD capacity, DWORD length, DWORD kind, DWORD rank) {
    /* Callers validate capacity and kind before sizing the payload. */
    U64 bytes = (U64)capacity * (kind == ARRAY_INT ? sizeof(I64) : 1);
    return allocate_resource(kind, length, bytes, rank);
}

static int new_array(I64 *out, DWORD count, DWORD kind, DWORD rank) {
    if (count > MAX_ARRAY_ELEMENTS || (kind != ARRAY_INT && kind != ARRAY_BOOL)) return 8;
    Resource *array = allocate_array(count, count, kind, rank);
    if (!array) return 6;
    *out = (I64)array;
    return 0;
}

int syle_new_array(I64 *out, DWORD count, DWORD kind, DWORD rank) {
    if (!count) return 8;
    return new_array(out, count, kind, rank);
}

static void store_element(Resource *array, DWORD index, I64 value) {
    /* Scalar stores also keep the constructor fill loop independent of CRT memset. */
    if (array->kind == ARRAY_INT) ((volatile I64 *)(array + 1))[index] = value;
    else ((volatile unsigned char *)(array + 1))[index] = (unsigned char)value;
}

int syle_collect_new(I64 *out, DWORD capacity, DWORD kind, DWORD rank) {
    if (capacity > MAX_ARRAY_ELEMENTS || (kind != ARRAY_INT && kind != ARRAY_BOOL)) return 8;
    Resource *array = allocate_array(capacity, 0, kind, rank);
    if (!array) return 6;
    /* The pending marker also distinguishes a zero-capacity builder. */
    array->pending_capacity = capacity + 1;
#ifdef SYLE_ACCOUNT
    record_collect_start(array, capacity);
#endif
    *out = (I64)array;
    return 0;
}

int syle_collect_append(Resource *array, I64 value) {
    if ((array->kind != ARRAY_INT && array->kind != ARRAY_BOOL) ||
        !array->pending_capacity || array->length >= array->pending_capacity - 1) return 7;
    DWORD index = array->length;
    store_element(array, index, value);
    array->length = index + 1;
#ifdef SYLE_ACCOUNT
    record_initialization(array, index);
#endif
    return 0;
}

int syle_collect_finish(Resource *array) {
    if ((array->kind != ARRAY_INT && array->kind != ARRAY_BOOL) ||
        !array->pending_capacity || array->length >= array->pending_capacity) return 7;
    array->pending_capacity = 0;
    event('K',array);
    return 0;
}

static int filled_array(I64 *out, I64 count, I64 initial, DWORD rank, DWORD kind) {
    if (count < 0 || (U64)count > MAX_ARRAY_ELEMENTS) return 8;
    I64 handle;
    int status = new_array(&handle, (DWORD)count, kind, rank);
    if (status) return status;
    Resource *array = (Resource *)handle;
    for (DWORD index = 0; index < (DWORD)count; ++index) {
#ifdef SYLE_ACCOUNT
        record_initialization(array, index);
#endif
        store_element(array, index, initial);
    }
    *out = handle;
    return 0;
}

int syle_new_int_array(I64 *out, I64 count, I64 initial, DWORD rank) {
    return filled_array(out, count, initial, rank, ARRAY_INT);
}

int syle_new_bool_array(I64 *out, I64 count, unsigned char initial, DWORD rank) {
    return filled_array(out, count, initial, rank, ARRAY_BOOL);
}

int syle_array_init(Resource *array, DWORD index, I64 value) {
    if (array->pending_capacity) return 7;
#ifdef SYLE_ACCOUNT
    check_array(array, 0);
#endif
    if (index >= array->length) return 7;
#ifdef SYLE_ACCOUNT
    record_initialization(array, index);
#endif
    store_element(array, index, value);
    return 0;
}

int syle_array_check(Resource *array, I64 index) {
    if (array->pending_capacity) return 7;
#ifdef SYLE_ACCOUNT
    check_array(array, 1);
#endif
    if (index < 0 || (U64)index >= array->length) return 7;
    return 0;
}

int syle_array_get(I64 *out, Resource *array, I64 index) {
    int status = syle_array_check(array, index);
    if (status) return status;
#ifdef SYLE_ACCOUNT
    check_element_position(array, index);
#endif
    event('I',array);
    DWORD at = (DWORD)index;
    *out = array->kind == ARRAY_INT ? ((const I64 *)(array + 1))[at]
                                 : ((const unsigned char *)(array + 1))[at];
    return 0;
}

int syle_array_set(Resource *array, I64 index, I64 value) {
    int status = syle_array_check(array, index);
    if (status) return status;
#ifdef SYLE_ACCOUNT
    check_element_position(array, index);
#endif
    event('W',array);
    store_element(array, (DWORD)index, value);
    return 0;
}

int syle_array_length(I64 *out, Resource *array) {
    if (array->pending_capacity) return 7;
#ifdef SYLE_ACCOUNT
    check_array(array, 1);
#endif
    event('N',array);
    *out = array->length;
    return 0;
}

/* SYL-031. The launcher supplies handles and keys in the raw command line. */
__declspec(dllimport) const unsigned short * __stdcall GetCommandLineW(void);
__declspec(dllimport) DWORD __stdcall GetFileType(void *);
__declspec(dllimport) int __stdcall GetFileInformationByHandleEx(void *, int, void *, DWORD);
__declspec(dllimport) int __stdcall SetFilePointerEx(void *, I64, I64 *, DWORD);
__declspec(dllimport) int __stdcall CloseHandle(void *);

enum { FILE_GRANT_MAX = 16, MODULE_PATH_MAX = 1024, FILE_NAME_MAX = 48 };
enum { FILE_KEY_MAX = MODULE_PATH_MAX + 2 + FILE_NAME_MAX };
enum { FILE_DISK = 1, FILE_ATTRIBUTE_TAG_INFO = 9, FILE_AT_START = 0, FILE_END_OF_FILE = 38 };
enum { FILE_DIRECTORY = 0x10, FILE_REPARSE_POINT = 0x400, FILE_OFFLINE = 0x1000 };
#define FILE_POSITION_MAX 0x7fffffffffffffffLL

typedef struct FileGrant {
    const unsigned short *key;
    void *handle;
    I64 cursor;
    DWORD key_length;
    unsigned short mode;
} FileGrant;

typedef struct FileGrantTable {
    DWORD count;
    FileGrant entries[FILE_GRANT_MAX];
} FileGrantTable;

/* COMDATs keep the grant table and page-sized scratch discardable. */
__declspec(selectany) FileGrantTable syle_file_grants = {0};
__declspec(selectany) unsigned char syle_file_scratch[MAX_ARRAY_ELEMENTS] = {0};

static int ascii_lower(unsigned short c) { return c >= 'a' && c <= 'z'; }
static int ascii_upper(unsigned short c) { return c >= 'A' && c <= 'Z'; }
static int ascii_digit(unsigned short c) { return c >= '0' && c <= '9'; }

static unsigned short lower_ascii(unsigned short c) {
    return ascii_upper(c) ? (unsigned short)(c + ('a' - 'A')) : c;
}

static int equal_wide_ascii(const unsigned short *wide, const char *ascii, DWORD count) {
    for (DWORD i = 0; i < count; ++i) {
        if (wide[i] != (unsigned char)ascii[i]) return 0;
    }
    return 1;
}

static int portable_file_stem(const unsigned short *stem, DWORD length) {
    if (!length) return 0;
    for (DWORD i = 0; i < length; ++i) {
        unsigned short c = stem[i];
        if (!ascii_lower(c) && !ascii_upper(c) && !ascii_digit(c) && c != '_' && c != '-') return 0;
    }
    if (length == 3 || length == 4) {
        unsigned short a = lower_ascii(stem[0]), b = lower_ascii(stem[1]), c = lower_ascii(stem[2]);
        if (length == 3) {
            if ((a == 'c' && b == 'o' && c == 'n') || (a == 'p' && b == 'r' && c == 'n') ||
                (a == 'a' && b == 'u' && c == 'x') || (a == 'n' && b == 'u' && c == 'l')) return 0;
        } else if (ascii_digit(stem[3]) && ((a == 'c' && b == 'o' && c == 'm') ||
                                            (a == 'l' && b == 'p' && c == 't'))) return 0;
    }
    return 1;
}

static int portable_module_path(const unsigned short *path, const unsigned short *end) {
    if (end - path <= 4 || end - path > MODULE_PATH_MAX ||
        !equal_wide_ascii(end - 4, ".syl", 4)) return 0;
    const unsigned short *stem = path;
    for (const unsigned short *at = path; at != end - 4; ++at) {
        if (*at == '/') {
            if (at - stem > 255 || !portable_file_stem(stem, (DWORD)(at - stem))) return 0;
            stem = at + 1;
        }
    }
    return end - stem <= 255 && portable_file_stem(stem, (DWORD)(end - 4 - stem));
}

static int valid_file_key(const unsigned short *key, const unsigned short *end) {
    const unsigned short *separator = key;
    while (separator != end && *separator != ':') ++separator;
    if (end - separator < 3 || separator[1] != ':') return 0;
    const unsigned short *name = separator + 2;
    if (end - name > FILE_NAME_MAX || !ascii_lower(*name)) return 0;
    for (const unsigned short *at = name + 1; at != end; ++at) {
        if (!ascii_lower(*at) && !ascii_digit(*at) && *at != '_') return 0;
    }
    return (separator - key == 5 && equal_wide_ascii(key, "entry", 5)) ||
           portable_module_path(key, separator);
}

static int same_file_key(const FileGrant *grant, const unsigned short *key, DWORD length) {
    if (grant->key_length != length) return 0;
    for (DWORD i = 0; i < length; ++i) {
        if (grant->key[i] != key[i]) return 0;
    }
    return 1;
}

static void close_file_grants(void) {
    while (syle_file_grants.count) {
        CloseHandle(syle_file_grants.entries[--syle_file_grants.count].handle);
    }
}

static DWORD kernel_handle_value(void *handle) {
    return (DWORD)(U64)handle & ~3UL;
}

int syle_file_enable(void) {
    static const char marker[] = "SYLECAP1";
    const unsigned short *at = GetCommandLineW();
    for (DWORD i = 0; i < sizeof(marker) - 1; ++i, ++at) {
        if (*at != (unsigned char)marker[i]) return 0;
    }
    if (*at != ' ') return *at < ' ' ? 9 : 0;
    ++at;
    if (!*at) return 0;

    DWORD input = kernel_handle_value(GetStdHandle((DWORD)-10));
    DWORD output = kernel_handle_value(GetStdHandle((DWORD)-11));
    DWORD error = kernel_handle_value(GetStdHandle((DWORD)-12));
    close_files = close_file_grants;
    while (*at) {
        DWORD count = syle_file_grants.count;
        unsigned short mode = *at;
        if (count == FILE_GRANT_MAX || (mode != 'r' && mode != 'w') || at[1] != ',') return 9;
        const unsigned short *key = at + 2;
        at = key;
        while (*at != ',' && *at && at - key < FILE_KEY_MAX) ++at;
        if (*at != ',' || !valid_file_key(key, at)) return 9;
        DWORD length = (DWORD)(at - key);
        ++at;

        U64 number = 0;
        for (DWORD i = 0; i < 16; ++i, ++at) {
            unsigned short c = *at;
            if (!ascii_digit(c) && (c < 'a' || c > 'f')) return 9;
            number = (number << 4) | (U64)(ascii_digit(c) ? c - '0' : c - 'a' + 10);
        }
        /* Windows uses 32 handle bits and ignores the two low tag bits. */
        if (*at != ';' || !number || (number & 3ULL) || number > 0xffffffffULL) return 9;
        ++at;
        void *handle = (void *)number;
        if (number == input || number == output || number == error) return 9;
        for (DWORD i = 0; i < count; ++i) {
            const FileGrant *other = &syle_file_grants.entries[i];
            if (other->handle == handle || same_file_key(other, key, length)) return 9;
        }

        /* FileAttributeTagInfo consists of the attribute mask followed by the tag. */
        DWORD info[2];
        if (GetFileType(handle) != FILE_DISK ||
            !GetFileInformationByHandleEx(handle, FILE_ATTRIBUTE_TAG_INFO, info, sizeof(info)) ||
            (info[0] & (FILE_DIRECTORY | FILE_REPARSE_POINT | FILE_OFFLINE))) return 9;

        FileGrant *grant = &syle_file_grants.entries[count];
        grant->key = key;
        grant->handle = handle;
        grant->cursor = 0;
        grant->key_length = length;
        grant->mode = mode;
        syle_file_grants.count = count + 1;
    }
    return 0;
}

static FileGrant *find_file_grant(const char *key, unsigned short mode) {
    DWORD length = 0;
    while (key[length]) ++length;
    for (DWORD i = 0; i < syle_file_grants.count; ++i) {
        FileGrant *grant = &syle_file_grants.entries[i];
        if (grant->mode == mode && grant->key_length == length &&
            equal_wide_ascii(grant->key, key, length)) return grant;
    }
    return 0;
}

#ifdef SYLE_ACCOUNT
/* Only the accounting runtime alters raw file progress, using real I/O for
   the first byte so a later injected fault leaves a committed prefix. */
enum FileTestMode { TEST_UNSET, TEST_NATIVE, TEST_SHORT, TEST_FAIL, TEST_ZERO, TEST_IMPOSSIBLE };
typedef struct FileTest { enum FileTestMode mode; int started; } FileTest;

static int test_text_is(const char *value, const char *expected) {
    while (*value && *value == *expected) { ++value; ++expected; }
    return *value == *expected;
}

static enum FileTestMode file_test_mode(const char *name) {
    static char value[16];
    DWORD length = GetEnvironmentVariableA(name, value, sizeof(value));
    if (!length || length >= sizeof(value)) return TEST_NATIVE;
    if (test_text_is(value, "short")) return TEST_SHORT;
    if (test_text_is(value, "fail")) return TEST_FAIL;
    if (test_text_is(value, "zero")) return TEST_ZERO;
    if (test_text_is(value, "impossible")) return TEST_IMPOSSIBLE;
    return TEST_NATIVE;
}

static enum FileTestMode test_file_io(FileTest *test, const char *name,
                                      DWORD *requested, DWORD *transferred) {
    if (!test->mode) test->mode = file_test_mode(name);
    if (test->mode == TEST_NATIVE) return TEST_NATIVE;
    if (!test->started || test->mode == TEST_SHORT) {
        test->started = 1;
        *requested = 1;
        return TEST_NATIVE;
    }
    *transferred = test->mode == TEST_IMPOSSIBLE ? *requested + 1 : 0;
    return test->mode;
}
#endif

static int raw_file_read(void *handle, void *bytes, DWORD requested, DWORD *transferred) {
#ifdef SYLE_ACCOUNT
    static FileTest test;
    enum FileTestMode mode = test_file_io(&test, "SYLE_TEST_FILE_READ", &requested, transferred);
    if (mode != TEST_NATIVE) return mode == TEST_FAIL ? 11 : 0;
#endif
    if (ReadFile(handle, bytes, requested, transferred, 0)) return 0;
    if (GetLastError() != FILE_END_OF_FILE) return 11;
    *transferred = 0;
    return 0;
}

static int raw_file_write(void *handle, const void *bytes, DWORD requested, DWORD *transferred) {
#ifdef SYLE_ACCOUNT
    static FileTest test;
    enum FileTestMode mode = test_file_io(&test, "SYLE_TEST_FILE_WRITE", &requested, transferred);
    if (mode != TEST_NATIVE) return mode == TEST_FAIL ? 11 : 0;
#endif
    return WriteFile(handle, bytes, requested, transferred, 0) ? 0 : 11;
}

int syle_file_read(I64 *out, const char *key, I64 offset, I64 length, DWORD rank) {
    if (offset < 0 || length < 0 || length > MAX_ARRAY_ELEMENTS ||
        offset > FILE_POSITION_MAX - length) return 10;
    const FileGrant *grant = find_file_grant(key, 'r');
    if (!grant) return 9;

    DWORD count = 0;
    if (length) {
        if (!SetFilePointerEx(grant->handle, offset, 0, FILE_AT_START)) return 11;
        DWORD wanted = (DWORD)length;
        while (count < wanted) {
            DWORD got = 0, remaining = wanted - count;
            if (raw_file_read(grant->handle, syle_file_scratch + count, remaining, &got) ||
                got > remaining) return 11;
            if (!got) break;
            count += got;
        }
    }

    Resource *array = allocate_array(count, count, ARRAY_INT, rank);
    if (!array) return 6;
    for (DWORD i = 0; i < count; ++i) {
        store_element(array, i, syle_file_scratch[i]);
#ifdef SYLE_ACCOUNT
        record_initialization(array, i);
#endif
    }
    *out = (I64)array;
    return 0;
}

int syle_file_write(const char *key, Resource *array) {
    if (array->kind != ARRAY_INT || array->pending_capacity || array->length > MAX_ARRAY_ELEMENTS) return 10;
#ifdef SYLE_ACCOUNT
    check_array(array, 1);
    DWORD access = latest(identity(array), 0, 0);
    if (!access || (loans[access - 1].kind != 'B' && loans[access - 1].kind != 'L')) ExitProcess(97);
#endif
    const I64 *values = (const I64 *)(array + 1);
    DWORD count = array->length;
    for (DWORD i = 0; i < count; ++i) {
        if ((U64)values[i] > 255) return 10;
        syle_file_scratch[i] = (unsigned char)values[i];
    }
    FileGrant *grant = find_file_grant(key, 'w');
    if (!grant) return 9;
    if (grant->cursor > FILE_POSITION_MAX - count) return 10;
    if (!count) return 0;
    if (!SetFilePointerEx(grant->handle, grant->cursor, 0, FILE_AT_START)) return 11;

    DWORD at = 0;
    while (at < count) {
        DWORD sent = 0, remaining = count - at;
        if (raw_file_write(grant->handle, syle_file_scratch + at, remaining, &sent) ||
            !sent || sent > remaining) return 11;
        at += sent;
        grant->cursor += sent;
    }
    return 0;
}

int syle_transfer(Resource *t, DWORD rank) {
    /* Validated lowering never transfers an unpublished builder. */
    if (t->pending_capacity) ExitProcess(2);
    event('M',t);
    unlink_resource(t);
    install(t, rank);
    return 0;
}

int syle_release(Resource *t) {
    if (!t) return 0; /* A moved slot has no remaining obligation. */
    event('D',t);
    unlink_resource(t);
    void *heap = GetProcessHeap();
    if (!heap || !HeapFree(heap, 0, t)) ExitProcess(2);
#ifdef SYLE_ACCOUNT
    freed();
#endif
    return 0;
}

int syle_leave(DWORD rank) {
    while (head && head->rank >= rank) syle_release(head);
    return 0;
}

int syle_write_text(Resource *t) {
    event('V',t);
    return syle_write_bytes((const char *)(t + 1), t->length);
}

int syle_show(Resource *t) {
    if (syle_write_text(t)) return 4;
    return syle_write_bytes("\n",1);
}

static void run(int evolution) {
    I64 value = 0;
    int status = syle_result(&value);
    /* Faults propagate without executing further language operations. All
       records are heap-resident and remain valid after native frames return. */
#ifdef SYLE_ACCOUNT
    if (status) end_loans(loan_count, 0);
#endif
    if (status) syle_leave(0);
    if (close_files) close_files();
    finished();
    if (!status) status = syle_display_int(value);
    if (status) {
        if (status < 1 || status > (evolution ? 12 : 3)) ExitProcess(2);
        static char message[5] = {'R', '0', '0', '0', '\n'};
        message[2] = (char)('0' + status / 10);
        message[3] = (char)('0' + status % 10);
        if (write_all((DWORD)-12, message, 5) && !evolution) ExitProcess(2);
        ExitProcess(1);
    }
    ExitProcess(0);
}

void syle_start(void) { run(0); }
void syle_start_evolution(void) { run(1); }
