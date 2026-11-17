use crate::executive::clock::Tick;

pub struct Task<C>{
    period: u64,
    offset: u64,
    run: fn(Tick, &mut C),
}
impl <C> Task<C>{
    pub const fn new(period: u64, offset: u64, run: fn(Tick, &mut C)) -> Result<Self, TaskError>{
        if period == 0{
            return Err(TaskError::InvalidPeriod);
        }
        if offset >= period{
            return Err(TaskError::OffsetNotLessThanPeriod);
        }
        Ok(
            Self{
                period,
                offset,
                run,
            }
        )
    }

    pub const fn is_due(&self, tick: Tick) -> bool{
        tick.value() % self.period == self.offset
    }

    pub fn run(&self, tick: Tick, context: &mut C){
        (self.run)(tick, context);
    }
}
impl <C> core::clone::Clone for Task<C>{
    fn clone(&self) -> Self{
        *self
    }
}
impl <C> core::marker::Copy for Task<C>{}
impl <C> core::fmt::Debug for Task<C>{
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result{
        f.debug_struct("Task")
            .field("period", &self.period)
            .field("offset", &self.offset)
            .finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskError{
    InvalidPeriod,
    OffsetNotLessThanPeriod
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(_: Tick, _: &mut ()) {}

    #[test]
    fn accepts_valid_task_configuration() {
        let task = Task::<()>::new(10, 3, run).expect("valid configuration");

        assert_eq!(task.period, 10);
        assert_eq!(task.offset, 3);
    }

    #[test]
    fn rejects_zero_period() {
        assert!(matches!(
            Task::<()>::new(0, 0, run),
            Err(TaskError::InvalidPeriod)
        ));
    }

    #[test]
    fn rejects_offset_equal_to_period() {
        assert!(matches!(
            Task::<()>::new(10, 10, run),
            Err(TaskError::OffsetNotLessThanPeriod)
        ));
        assert!(Task::<()>::new(10, 9, run).is_ok());
    }

    #[test]
    fn task_copy_with_non_copy_context() {
        struct NotCopy;
        fn run_not_copy(_: Tick, _: &mut NotCopy) {}

        let task = Task::<NotCopy>::new(10, 3, run_not_copy).expect("valid configuration");
        let task_copy = task;

        assert_eq!(task.period, task_copy.period);
        assert_eq!(task.offset, task_copy.offset);
    }

    #[test]
    fn is_due_period_10_offset_3() {
        let task = Task::<()>::new(10, 3, run).expect("valid configuration");

        assert!(task.is_due(Tick::new(3)));
        assert!(task.is_due(Tick::new(13)));
        assert!(task.is_due(Tick::new(23)));

        assert!(!task.is_due(Tick::new(0)));
        assert!(!task.is_due(Tick::new(4)));
        assert!(!task.is_due(Tick::new(10)));
        assert!(!task.is_due(Tick::new(12)));
    }

    #[test]
    fn is_due_offset_0() {
        let task = Task::<()>::new(10, 0, run).expect("valid configuration");

        assert!(task.is_due(Tick::new(0)));
        assert!(task.is_due(Tick::new(10)));
    }
}