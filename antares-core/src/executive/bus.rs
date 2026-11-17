use crate::ring_buffer::RingBuffer;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    SensorUpdate { sensor: u8, value: i32 },
    Fault { source: u8, code: u16 },
}

const MESSAGE_QUEUE_CAPACITY: usize = 16;
pub struct Context {
    messages: RingBuffer<Message, MESSAGE_QUEUE_CAPACITY>,
    dropped: u32,
}
impl Context {
    pub fn new() -> Self {
        Self {
            messages: RingBuffer::new(),
            dropped: 0,
        }
    }

    pub fn send(&mut self, message: Message) -> Result<(), BusError> {
        match self.messages.push(message) {
            Ok(()) => Ok(()),
            Err(_) => {
                self.dropped = self.dropped.saturating_add(1);
                Err(BusError::MessageQueueFull)
            }
        }
    }

    pub fn receive(&mut self) -> Option<Message> {
        self.messages.pop()
    }

    pub fn dropped_count(&self) -> u32 {
        self.dropped
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum BusError {
    MessageQueueFull,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_are_received_in_send_order() {
        let mut context = Context::new();
        let messages = [
            Message::SensorUpdate {
                sensor: 1,
                value: 10,
            },
            Message::Fault {
                source: 2,
                code: 20,
            },
            Message::SensorUpdate {
                sensor: 3,
                value: 30,
            },
        ];

        for message in messages {
            assert_eq!(context.send(message), Ok(()));
        }

        for message in messages {
            assert_eq!(context.receive(), Some(message));
        }
    }

    #[test]
    fn receiving_from_empty_queue_returns_none() {
        let mut context = Context::new();

        assert_eq!(context.receive(), None);
    }

    #[test]
    fn sending_to_full_queue_returns_error_and_increments_drop_count() {
        let mut context = Context::new();
        let message = Message::SensorUpdate {
            sensor: 1,
            value: 10,
        };

        for _ in 0..MESSAGE_QUEUE_CAPACITY {
            assert_eq!(context.send(message), Ok(()));
        }

        assert_eq!(context.send(message), Err(BusError::MessageQueueFull));
        assert_eq!(context.dropped_count(), 1);
    }

    #[test]
    fn sending_after_receiving_from_full_queue_succeeds() {
        let mut context = Context::new();
        let message = Message::SensorUpdate {
            sensor: 1,
            value: 10,
        };

        for _ in 0..MESSAGE_QUEUE_CAPACITY {
            assert_eq!(context.send(message), Ok(()));
        }
        assert_eq!(context.receive(), Some(message));

        assert_eq!(context.send(message), Ok(()));
    }
}
