use crate::executive::clock::Tick;
use crate::executive::task::Task;

mod clock;
mod task;
mod bus;

pub struct Executive<C, const N: usize>{
    tick: Tick,
    tasks: [Task<C>; N]
}
impl <C, const N: usize> Executive<C, N>{
    pub const fn new(tasks: [Task<C>; N]) -> Self{
        Self{
            tick: Tick::new(0),
            tasks
        }
    }

    pub fn step(&mut self, context: &mut C){
        for task in self.tasks.iter(){
            if task.is_due(self.tick){
                task.run(self.tick, context);
            }
        }
        self.tick = self.tick.next();
    }

    pub const fn tick(&self) -> Tick{
        self.tick
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}