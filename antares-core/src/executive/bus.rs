use crate::ring_buffer::RingBuffer;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message{
    SensorUpdate { sensor: u8, value: i32 },
    Fault { source: u8, code: u16},
}

const MESSAGE_QUEUE_CAPACITY: usize = 16;
pub struct Context{
    messages: RingBuffer<Message, MESSAGE_QUEUE_CAPACITY>,
    dropped: u32,
}
impl Context{
    pub fn new() -> Self{
        Self{
            messages: RingBuffer::new(),
            dropped: 0,
        }
    }

    pub fn send(&mut self, message: Message) -> Result<(),BusError>{
        match self.messages.push(message) {
            Ok(()) => Ok(()),
            Err(_) => {
                let _ = self.dropped.saturating_add(1);
                Err(BusError::MessageQueueFull)
            }
        }
    }

    pub fn receive(&mut self) -> Option<Message>{
        match self.messages.pop(){
            Some(message) => Some(message),
            None => None,
        }
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum BusError{
    MessageQueueFull,
}