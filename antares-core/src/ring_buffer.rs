pub struct RingBuffer<T, const N: usize> {
    buffer: [Option<T>; N],
    head: usize,
    len: usize,
}
impl<T, const N: usize> RingBuffer<T, N> {
    pub const fn new() -> Self {
        const { assert!(N > 0, "RingBuffer size must be greater than 0") };
        Self {
            buffer: [const { None }; N],
            head: 0,
            len: 0,
        }
    }

    pub fn push(&mut self, item: T) -> Result<(), T> {
        if self.len == N {
            return Err(item);
        }
        let write_slot = (self.head + self.len) % N;
        self.buffer[write_slot] = Some(item);
        self.len += 1;
        Ok(())
    }

    pub fn pop(&mut self) -> Option<T> {
        if self.len == 0 {
            return None;
        }
        let item = self.buffer[self.head].take();
        self.head = (self.head + 1) % N;
        self.len -= 1;
        item
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn is_full(&self) -> bool {
        self.len == N
    }

    pub fn capacity(&self) -> usize {
        N
    }

    pub fn peek(&self) -> Option<&T> {
        if self.len == 0 {
            return None;
        }
        self.buffer[self.head].as_ref()
    }

    pub fn clear(&mut self) {
        for i in 0..self.len {
            let index = (self.head + i) % N;
            self.buffer[index] = None;
        }
        self.head = 0;
        self.len = 0;
    }

    pub fn push_overwrite(&mut self, item: T) -> Option<T> {
        if self.len == N {
            let evicted = self.buffer[self.head].replace(item);
            self.head = (self.head + 1) % N;
            evicted
        } else {
            let write_slot = (self.head + self.len) % N;
            self.buffer[write_slot] = Some(item);
            self.len += 1;
            None
        }
    }
}
impl<T, const N: usize> Default for RingBuffer<T, N> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[derive(Debug, Clone)]
    enum Op {
        Push(i32),
        PushOverwrite(i32),
        Pop,
    }

    proptest! {
        #[test]
        fn operations_preserve_buffer_behavior(
            ops in prop::collection::vec(
                prop_oneof![
                    any::<i32>().prop_map(Op::Push),
                    any::<i32>().prop_map(Op::PushOverwrite),
                    Just(Op::Pop),
                ],
                0..200,
            )
        ) {
            let mut buffer: RingBuffer<i32, 3> = RingBuffer::new();
            let mut model = std::collections::VecDeque::new();

            for op in ops {
                match op {
                    Op::Push(value) => {
                        let actual = buffer.push(value);
                        let expected = if model.len() < 3 {
                            model.push_back(value);
                            Ok(())
                        } else {
                            Err(value)
                        };

                        prop_assert_eq!(actual, expected);
                    }
                    Op::PushOverwrite(value) => {
                        let expected = if model.len() == 3 {
                            let evicted = model.pop_front();
                            model.push_back(value);
                            evicted
                        } else {
                            model.push_back(value);
                            None
                        };

                        prop_assert_eq!(buffer.push_overwrite(value), expected);
                    }
                    Op::Pop => {
                        prop_assert_eq!(buffer.pop(), model.pop_front());
                    }
                }

                prop_assert_eq!(buffer.len(), model.len());
                prop_assert_eq!(buffer.is_empty(), model.is_empty());
                prop_assert_eq!(buffer.is_full(), model.len() == 3);
            }
        }
    }

    #[test]
    fn new_buffer_is_empty() {
        let buffer: RingBuffer<i32, 3> = RingBuffer::new();

        assert_eq!(buffer.len(), 0);
        assert!(buffer.is_empty());
        assert!(!buffer.is_full());
    }

    #[test]
    fn push_then_pop_returns_the_same_item() {
        let mut buffer: RingBuffer<i32, 3> = RingBuffer::new();

        assert_eq!(buffer.push(42), Ok(()));
        assert_eq!(buffer.pop(), Some(42));
    }

    #[test]
    fn preserves_fifo_order() {
        let mut buffer: RingBuffer<i32, 3> = RingBuffer::new();

        buffer.push(1).unwrap();
        buffer.push(2).unwrap();
        buffer.push(3).unwrap();

        assert_eq!(buffer.pop(), Some(1));
        assert_eq!(buffer.pop(), Some(2));
        assert_eq!(buffer.pop(), Some(3));
    }

    #[test]
    fn pushing_into_full_buffer_returns_the_item() {
        let mut buffer: RingBuffer<i32, 2> = RingBuffer::new();

        buffer.push(1).unwrap();
        buffer.push(2).unwrap();

        assert_eq!(buffer.push(3), Err(3));
    }

    #[test]
    fn push_overwrite_returns_evicted_item() {
        let mut buffer: RingBuffer<i32, 2> = RingBuffer::new();

        assert_eq!(buffer.push_overwrite(1), None);
        assert_eq!(buffer.push_overwrite(2), None);
        assert_eq!(buffer.push_overwrite(3), Some(1));
        assert_eq!(buffer.pop(), Some(2));
        assert_eq!(buffer.pop(), Some(3));
    }

    #[test]
    fn popping_empty_buffer_returns_none() {
        let mut buffer: RingBuffer<i32, 2> = RingBuffer::new();

        assert_eq!(buffer.pop(), None);
    }

    #[test]
    fn wraps_around_after_popping_and_pushing() {
        let mut buffer: RingBuffer<i32, 4> = RingBuffer::new();

        for item in 1..=4 {
            buffer.push(item).unwrap();
        }
        assert_eq!(buffer.pop(), Some(1));
        assert_eq!(buffer.pop(), Some(2));
        buffer.push(5).unwrap();
        buffer.push(6).unwrap();

        for item in 3..=6 {
            assert_eq!(buffer.pop(), Some(item));
        }
        assert!(buffer.is_empty());
    }

    #[test]
    fn single_item_buffer_wraps_on_every_operation() {
        let mut buffer: RingBuffer<i32, 1> = RingBuffer::new();

        buffer.push(1).unwrap();
        assert_eq!(buffer.pop(), Some(1));
        buffer.push(2).unwrap();
        assert_eq!(buffer.pop(), Some(2));
    }

    #[test]
    fn clear_resets_a_partly_wrapped_buffer() {
        let mut buffer: RingBuffer<i32, 3> = RingBuffer::new();

        buffer.push(1).unwrap();
        buffer.push(2).unwrap();
        assert_eq!(buffer.pop(), Some(1));
        buffer.push(3).unwrap();
        buffer.clear();

        assert!(buffer.is_empty());
        assert_eq!(buffer.pop(), None);
        buffer.push(4).unwrap();
        assert_eq!(buffer.pop(), Some(4));
    }
}
