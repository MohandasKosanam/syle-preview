//! Canonical IR heap. Each invocation has lexical owner stacks and a separate
//! pending expression stack. Integer handles are monotonically allocated.
use crate::ir::{Element, Parameter, Ty};

enum Payload {
    Text(String),
    Array {
        element: Element,
        values: Vec<i128>,
        initialized: usize,
    },
    Builder {
        element: Element,
        capacity: usize,
        prefix: Vec<i128>,
    },
}
impl Payload {
    fn storage_bytes(&self) -> usize {
        match self {
            Self::Text(text) => text.capacity(),
            Self::Array { values, .. } => values.capacity() * size_of::<i128>(),
            Self::Builder { prefix, .. } => prefix.capacity() * size_of::<i128>(),
        }
    }

    fn allocation(&self) -> (char, i128) {
        let (kind, bytes) = match self {
            Self::Text(text) => ('t', text.len()),
            Self::Array {
                element: Element::Int,
                values,
                ..
            } => ('i', values.len() * 8),
            Self::Array {
                element: Element::Bool,
                values,
                ..
            } => ('b', values.len()),
            Self::Builder {
                element: Element::Int,
                capacity,
                ..
            } => ('i', capacity * 8),
            Self::Builder {
                element: Element::Bool,
                capacity,
                ..
            } => ('b', *capacity),
        };
        (kind, (32 + bytes) as i128)
    }
    fn initialized(&self) -> bool {
        match self {
            Self::Text(_) => true,
            Self::Array {
                values,
                initialized,
                ..
            } => *initialized == values.len(),
            Self::Builder { .. } => false,
        }
    }
}
#[derive(Default)]
struct Frame {
    borrowed: std::collections::HashMap<usize, usize>,
    scopes: Vec<Vec<i128>>,
    pending: Vec<i128>,
    slots: std::collections::HashMap<usize, usize>,
}
struct Loan {
    resource: i128,
    kind: char,
    parent: Option<usize>,
    mutable_traversal: bool,
    element_index: Option<usize>,
}
impl Loan {
    fn exclusive(&self) -> bool {
        matches!(self.kind, 'X' | 'Y')
    }
}
#[derive(Default)]
pub(crate) struct Resources {
    frames: Vec<Frame>,
    live: std::collections::HashMap<i128, Payload>,
    pub events: Vec<(char, i128)>,
    pub fail: usize,
    pub detailed: bool,
    pub discard_trace: bool,
    browser: bool,
    bytes: usize,
    open_scopes: usize,
    count: usize,
    loans: Vec<Loan>,
}
impl Resources {
    pub fn for_browser() -> Self {
        Self {
            browser: true,
            ..Self::default()
        }
    }

    pub fn can_allocate(&self, bytes: usize) -> bool {
        const MAX_LIVE_PAYLOADS: usize = 1024;
        const MAX_LIVE_BYTES: usize = 2 * 1024 * 1024;
        !self.browser
            || (self.live.len() < MAX_LIVE_PAYLOADS && bytes <= MAX_LIVE_BYTES - self.bytes)
    }

    pub fn trace(&mut self, kind: char, value: i128) {
        if !self.browser {
            self.events.push((kind, value));
        }
    }

    pub fn access_work(&self) -> usize {
        1 + self.loans.len() / 16
    }

    pub fn owner_work(&self) -> usize {
        self.access_work() + (self.live.len() + self.open_scopes + self.frames.len()) / 16
    }

    pub fn scope_cleanup_work(&self) -> usize {
        self.frames.last().unwrap().scopes.last().unwrap().len() * self.access_work()
    }

    pub fn frame_cleanup_work(&self) -> usize {
        let frame = self.frames.last().unwrap();
        frame.scopes.len()
            + (frame.pending.len() + frame.scopes.iter().map(Vec::len).sum::<usize>())
                * self.access_work()
    }

    fn active(&self, id: i128) -> bool {
        self.loans.iter().any(|loan| loan.resource == id)
    }
    fn start_access(&mut self, id: i128, kind: char, parent: Option<usize>) {
        if !self.browser
            && let Some(origin) = parent
            && !self.loans.iter().any(|child| child.parent == Some(origin))
        {
            self.trace('S', id);
        }
        self.trace(kind, id);
        self.loans.push(Loan {
            resource: id,
            kind,
            parent,
            mutable_traversal: false,
            element_index: None,
        });
    }
    pub fn loan(&mut self, slot: usize, id: i128, exclusive: bool) {
        assert!(self.live[&id].initialized());
        let incoming = self.frames.last().unwrap().borrowed.get(&slot).copied();
        match incoming {
            None if exclusive => {
                assert!(!self.active(id));
                self.start_access(id, 'X', None);
            }
            None => {
                assert!(
                    !self
                        .loans
                        .iter()
                        .any(|loan| loan.resource == id && loan.exclusive())
                );
                self.start_access(id, 'B', None);
            }
            Some(origin) => {
                let grant = &self.loans[origin];
                assert_eq!(grant.resource, id);
                if grant.exclusive() {
                    assert!(
                        !self.loans[origin + 1..]
                            .iter()
                            .any(|loan| { loan.resource == id && (exclusive || loan.exclusive()) })
                    );
                    self.start_access(id, if exclusive { 'Y' } else { 'L' }, Some(origin));
                } else {
                    assert!(!exclusive);
                    self.start_access(id, 'L', None);
                }
            }
        }
    }
    pub fn reserve(&mut self, slot: usize, id: i128) {
        if let Some(&origin) = self.frames.last().unwrap().borrowed.get(&slot) {
            assert!(self.loans[origin].exclusive());
            assert_eq!(self.loans[origin].resource, id);
            assert!(
                !self.loans[origin + 1..]
                    .iter()
                    .any(|loan| loan.resource == id)
            );
        } else {
            assert!(!self.active(id));
        }
        assert!(self.live[&id].initialized());
        self.start_access(id, 'P', None);
    }
    pub fn mutable_traversal(&mut self, slot: usize, id: i128) {
        self.loan(slot, id, true);
        self.loans.last_mut().unwrap().mutable_traversal = true;
        self.trace('H', id);
    }
    pub fn element_loan(&mut self, id: i128, index: usize) {
        let traversal = self.current_access(id);
        assert!(traversal.mutable_traversal);
        assert!(index < self.elements(id).len());
        self.start_access(id, 'Q', None);
        self.loans.last_mut().unwrap().element_index = Some(index);
        self.trace('j', index as i128);
    }
    fn current_access(&self, id: i128) -> &Loan {
        self.loans
            .iter()
            .rev()
            .find(|loan| loan.resource == id)
            .expect("missing resource access")
    }
    pub fn end_call(&mut self, n: usize) {
        self.end(n, true);
    }
    fn end(&mut self, n: usize, resume: bool) {
        for _ in 0..n {
            let loan = self.loans.pop().unwrap();
            self.trace('E', loan.resource);
            if !self.browser
                && let Some(origin) = loan.parent
                && resume
                && !self.loans.iter().any(|child| child.parent == Some(origin))
            {
                self.trace('U', loan.resource);
            }
        }
    }
    pub fn enter(&mut self) {
        self.frames.push(Frame::default());
        self.open()
    }
    pub fn enter_call(
        &mut self,
        parameters: &[Parameter],
        args: &[i128],
        resource: impl Fn(Ty, i128) -> i128,
    ) -> usize {
        self.enter();
        let count = parameters.iter().filter(|p| p.borrowed()).count();
        let mut grant = self.loans.len() - count;
        for (slot, (&parameter, &arg)) in parameters.iter().zip(args).enumerate() {
            if parameter.borrowed() {
                assert_eq!(self.loans[grant].resource, arg);
                assert_eq!(self.loans[grant].exclusive(), parameter.exclusive());
                self.frames.last_mut().unwrap().borrowed.insert(slot, grant);
                grant += 1;
            } else if parameter.owned() {
                self.bind(slot, resource(parameter.ty(), arg), true);
            }
        }
        count
    }
    pub fn open(&mut self) {
        if self.browser {
            self.open_scopes += 1;
        }
        self.frames.last_mut().unwrap().scopes.push(vec![])
    }
    fn allocate(&mut self, payload: Payload) -> Option<i128> {
        self.count += 1;
        if self.count == self.fail {
            return None;
        }
        let id = self.count as i128;
        self.trace('A', id);
        if self.detailed {
            self.events.push(payload.allocation());
        }
        if self.browser {
            self.bytes += payload.storage_bytes();
        }
        self.live.insert(id, payload);
        self.frames.last_mut().unwrap().pending.push(id);
        Some(id)
    }
    pub fn create(&mut self, text: String) -> Option<i128> {
        self.allocate(Payload::Text(text))
    }
    pub fn array(&mut self, element: Element, count: usize) -> Option<i128> {
        self.allocate(Payload::Array {
            element,
            values: vec![0; count],
            initialized: 0,
        })
    }
    pub fn collect(&mut self, element: Element, capacity: usize) -> Option<i128> {
        self.allocate(Payload::Builder {
            element,
            capacity,
            prefix: Vec::with_capacity(capacity),
        })
    }
    pub fn append(&mut self, id: i128, value: i128) {
        let Payload::Builder {
            element,
            capacity,
            prefix,
        } = self.live.get_mut(&id).unwrap()
        else {
            panic!("projection without a pending collection");
        };
        assert!(prefix.len() < *capacity);
        assert!(*element == Element::Int || matches!(value, 0 | 1));
        prefix.push(value);
        self.trace('J', id);
    }
    pub fn seal(&mut self, id: i128) {
        let Payload::Builder {
            element, prefix, ..
        } = self.live.remove(&id).unwrap()
        else {
            panic!("publishing a resource that is not a pending collection");
        };
        self.live.insert(
            id,
            Payload::Array {
                element,
                initialized: prefix.len(),
                values: prefix,
            },
        );
        self.trace('K', id);
    }
    pub fn initialize(&mut self, id: i128, index: usize, value: i128) {
        let Payload::Array {
            element,
            values,
            initialized,
        } = self.live.get_mut(&id).unwrap()
        else {
            panic!("literal element without array");
        };
        assert_eq!(*initialized, index);
        assert!(*element == Element::Int || matches!(value, 0 | 1));
        values[index] = value;
        *initialized += 1;
        self.trace('J', id);
    }
    fn elements(&self, id: i128) -> &[i128] {
        assert!(self.active(id));
        let Payload::Array {
            values,
            initialized,
            ..
        } = &self.live[&id]
        else {
            panic!("array access to Text");
        };
        assert_eq!(*initialized, values.len());
        values
    }
    pub fn shared_array(&self, id: i128) -> &[i128] {
        assert!(matches!(self.current_access(id).kind, 'B' | 'L'));
        self.elements(id)
    }
    pub fn length(&mut self, id: i128) -> i128 {
        assert!(self.current_access(id).element_index.is_none());
        let count = self.elements(id).len();
        self.trace('N', id);
        count as i128
    }
    pub fn bounds(&self, id: i128, index: i128) -> Option<usize> {
        usize::try_from(index)
            .ok()
            .filter(|&index| index < self.elements(id).len())
    }
    pub fn element(&mut self, id: i128, index: usize) -> i128 {
        let access = self.current_access(id);
        assert!(!access.mutable_traversal);
        if let Some(granted) = access.element_index {
            assert_eq!(granted, index);
        }
        let value = self.elements(id)[index];
        self.trace('I', id);
        value
    }
    pub fn update(&mut self, id: i128, index: usize, value: i128) {
        if let Some(granted) = self.current_access(id).element_index {
            assert_eq!(granted, index);
        } else {
            let reservation = self.loans.last().unwrap();
            assert_eq!((reservation.resource, reservation.kind), (id, 'P'));
        }
        let Payload::Array {
            element,
            values,
            initialized,
        } = self.live.get_mut(&id).unwrap()
        else {
            panic!("array write to Text");
        };
        assert_eq!(*initialized, values.len());
        assert!(*element == Element::Int || matches!(value, 0 | 1));
        values[index] = value;
        self.trace('W', id);
    }
    fn detach(&mut self, id: i128) {
        assert!(!self.active(id));
        assert!(self.live[&id].initialized());
        for f in self.frames.iter_mut().rev() {
            for list in std::iter::once(&mut f.pending).chain(f.scopes.iter_mut().rev()) {
                if let Some(i) = list.iter().position(|v| *v == id) {
                    list.remove(i);
                    return;
                }
            }
        }
        panic!("missing owner")
    }
    pub fn prepare(&mut self, id: i128, returning: bool) {
        if id == 0 {
            return;
        }
        self.detach(id);
        self.trace('M', id);
        let index = self.frames.len() - 1 - usize::from(returning);
        self.frames[index].pending.push(id);
    }
    pub fn bind(&mut self, slot: usize, id: i128, fresh: bool) {
        if id != 0 {
            self.detach(id);
            self.trace('M', id);
        }
        let f = self.frames.last_mut().unwrap();
        if fresh {
            f.slots.insert(slot, f.scopes.len() - 1);
        }
        if id != 0 {
            f.scopes[f.slots[&slot]].push(id);
        }
    }
    pub fn view(&mut self, id: i128) -> &str {
        self.trace('V', id);
        self.text(id)
    }
    pub fn access_text(&mut self, id: i128) -> &str {
        assert!(self.active(id));
        self.trace('T', id);
        self.text(id)
    }
    pub fn text_len(&self, id: i128) -> usize {
        self.text(id).len()
    }
    pub fn access_text_pair(&mut self, [first, second]: [i128; 2]) -> (&str, &str) {
        assert!(self.active(first));
        assert!(self.active(second));
        self.trace('T', first);
        self.trace('T', second);
        (self.text(first), self.text(second))
    }
    fn text(&self, id: i128) -> &str {
        let Payload::Text(text) = &self.live[&id] else {
            panic!("Text access to array")
        };
        text
    }
    fn destroy(&mut self, id: i128) {
        assert!(!self.active(id));
        let payload = self.live.remove(&id).expect("missing allocation");
        if self.browser {
            self.bytes -= payload.storage_bytes();
        }
        self.trace('D', id);
        self.trace('F', id);
    }
    pub fn release(&mut self, id: i128) {
        if id != 0 {
            self.detach(id);
            self.destroy(id)
        }
    }
    pub fn close(&mut self) {
        if self.browser {
            self.open_scopes -= 1;
        }
        for id in self
            .frames
            .last_mut()
            .unwrap()
            .scopes
            .pop()
            .unwrap()
            .into_iter()
            .rev()
        {
            self.destroy(id)
        }
    }
    pub fn leave(&mut self) {
        let f = self.frames.pop().unwrap();
        if self.browser {
            self.open_scopes -= f.scopes.len();
        }
        for list in std::iter::once(f.pending).chain(f.scopes.into_iter().rev()) {
            for id in list.into_iter().rev() {
                self.destroy(id)
            }
        }
    }
    pub fn finish(&mut self, fault: bool) {
        if fault {
            self.end(self.loans.len(), false);
        }
        assert!(self.loans.is_empty());
        while !self.frames.is_empty() {
            self.leave()
        }
        assert!(self.live.is_empty());
    }
}
