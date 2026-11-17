use crate::executive::clock::Tick;
use crate::executive::task::Task;

mod bus;
mod clock;
mod task;

pub struct Executive<C, const N: usize> {
    tick: Tick,
    tasks: [Task<C>; N],
}
impl<C, const N: usize> Executive<C, N> {
    pub const fn new(tasks: [Task<C>; N]) -> Self {
        Self {
            tick: Tick::new(0),
            tasks,
        }
    }

    pub fn step(&mut self, context: &mut C) {
        for task in self.tasks.iter() {
            if task.is_due(self.tick) {
                task.run(self.tick, context);
            }
        }
        self.tick = self.tick.next();
    }

    pub const fn tick(&self) -> Tick {
        self.tick
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::executive::bus::{Context as BusContext, Message};

    struct TestContext {
        bus: BusContext,
        received_count: u32,
        last_value_seen: Option<i32>,
        received_values: std::vec::Vec<i32>,
    }

    impl TestContext {
        fn new() -> Self {
            Self {
                bus: BusContext::new(),
                received_count: 0,
                last_value_seen: None,
                received_values: std::vec::Vec::new(),
            }
        }
    }

    fn producer(tick: Tick, context: &mut TestContext) {
        let _ = context.bus.send(Message::SensorUpdate {
            sensor: 1,
            value: tick.value() as i32,
        });
    }

    fn consumer(_tick: Tick, context: &mut TestContext) {
        while let Some(message) = context.bus.receive() {
            if let Message::SensorUpdate { value, .. } = message {
                context.received_count += 1;
                context.last_value_seen = Some(value);
                context.received_values.push(value);
            }
        }
    }

    #[test]
    fn counter_period_1_over_100_steps() {
        fn increment(_tick: Tick, count: &mut u32) {
            *count += 1;
        }

        let task = Task::new(1, 0, increment).expect("valid task");
        let mut executive = Executive::new([task]);
        let mut count = 0;

        for _ in 0..100 {
            executive.step(&mut count);
        }

        assert_eq!(count, 100);
        assert_eq!(executive.tick(), Tick::new(100));
    }

    #[test]
    fn counter_period_10_over_100_steps() {
        fn increment(_tick: Tick, count: &mut u32) {
            *count += 1;
        }

        let task = Task::new(10, 0, increment).expect("valid task");
        let mut executive = Executive::new([task]);
        let mut count = 0;

        for _ in 0..100 {
            executive.step(&mut count);
        }

        assert_eq!(count, 10);
        assert_eq!(executive.tick(), Tick::new(100));
    }

    #[test]
    fn same_tick_ordering() {
        fn record_first(_tick: Tick, log: &mut std::vec::Vec<&'static str>) {
            log.push("first");
        }

        fn record_second(_tick: Tick, log: &mut std::vec::Vec<&'static str>) {
            log.push("second");
        }

        fn record_third(_tick: Tick, log: &mut std::vec::Vec<&'static str>) {
            log.push("third");
        }

        let task_first = Task::new(1, 0, record_first).expect("valid task");
        let task_second = Task::new(1, 0, record_second).expect("valid task");
        let task_third = Task::new(1, 0, record_third).expect("valid task");

        let mut executive = Executive::new([task_first, task_second, task_third]);
        let mut log = std::vec::Vec::new();

        executive.step(&mut log);

        assert_eq!(log.as_slice(), &["first", "second", "third"]);
        assert_eq!(executive.tick(), Tick::new(1));
    }

    #[test]
    fn producer_consumer_delivery_order_and_no_loss() {
        let producer_task = Task::new(1, 0, producer).expect("valid task");
        let consumer_task = Task::new(10, 0, consumer).expect("valid task");

        let mut executive = Executive::new([producer_task, consumer_task]);
        let mut context = TestContext::new();

        // Step for 101 ticks (0 through 100 inclusive) so consumer runs on ticks 0, 10, ..., 100
        for _ in 0..=100 {
            executive.step(&mut context);
        }

        // All 101 messages sent at ticks 0..=100 should be received
        assert_eq!(context.received_count, 101);
        assert_eq!(context.last_value_seen, Some(100));
        assert_eq!(context.bus.dropped_count(), 0);

        // Verify values are strictly increasing (FIFO delivery order)
        assert!(context.received_values.windows(2).all(|w| w[0] < w[1]));
        let expected: std::vec::Vec<i32> = (0..=100).collect();
        assert_eq!(context.received_values, expected);
        assert_eq!(executive.tick(), Tick::new(101));
    }

    #[test]
    fn producer_consumer_overflow_at_period_20() {
        let producer_task = Task::new(1, 0, producer).expect("valid task");
        let consumer_task = Task::new(20, 0, consumer).expect("valid task");

        let mut executive = Executive::new([producer_task, consumer_task]);
        let mut context = TestContext::new();

        // Tick 0: producer sends 0, consumer drains 0 -> 0 drops
        executive.step(&mut context);
        assert_eq!(context.bus.dropped_count(), 0);
        assert_eq!(context.received_count, 1);

        // Run across 5 cycles of 20 ticks each (ticks 1..=100)
        // In each 20-tick cycle:
        // - 16 messages fit in queue
        // - 4 messages overflow and get dropped
        for cycle in 1..=5 {
            for _ in 0..20 {
                executive.step(&mut context);
            }
            assert_eq!(
                context.bus.dropped_count(),
                cycle * 4,
                "dropped count should increase by exactly 4 per cycle"
            );
        }

        // Total received: 1 (at tick 0) + 5 * 16 (at ticks 20, 40, 60, 80, 100) = 81 messages
        assert_eq!(context.received_count, 1 + 5 * 16);
        assert_eq!(context.bus.dropped_count(), 20);

        // Verify FIFO order is preserved among all delivered messages
        assert!(context.received_values.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn producer_consumer_determinism() {
        let task_prod1 = Task::new(1, 0, producer).expect("valid task");
        let task_cons1 = Task::new(10, 0, consumer).expect("valid task");
        let mut exec1 = Executive::new([task_prod1, task_cons1]);
        let mut ctx1 = TestContext::new();

        let task_prod2 = Task::new(1, 0, producer).expect("valid task");
        let task_cons2 = Task::new(10, 0, consumer).expect("valid task");
        let mut exec2 = Executive::new([task_prod2, task_cons2]);
        let mut ctx2 = TestContext::new();

        for _ in 0..100 {
            exec1.step(&mut ctx1);
            exec2.step(&mut ctx2);
        }

        assert_eq!(exec1.tick(), exec2.tick());
        assert_eq!(ctx1.received_count, ctx2.received_count);
        assert_eq!(ctx1.last_value_seen, ctx2.last_value_seen);
        assert_eq!(ctx1.received_values, ctx2.received_values);
        assert_eq!(ctx1.bus.dropped_count(), ctx2.bus.dropped_count());
    }
}
