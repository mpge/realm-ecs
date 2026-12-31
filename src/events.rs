/// A double-buffered event queue. Producers append to the pending batch while
/// readers share the last published batch. Call [`update`](Self::update) at
/// the desired boundary, typically once per simulation tick.
pub struct Events<T> {
    published: Vec<T>,
    pending: Vec<T>,
}

impl<T> Default for Events<T> {
    fn default() -> Self {
        Self {
            published: Vec::new(),
            pending: Vec::new(),
        }
    }
}

impl<T> Events<T> {
    /// Creates an empty queue.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends an event for the next publication.
    pub fn send(&mut self, event: T) {
        self.pending.push(event);
    }

    /// Returns the last published batch in send order. Reading preserves the batch.
    pub fn read(&self) -> &[T] {
        &self.published
    }

    /// Takes the published events in order for a single consumer. Dropping
    /// the iterator discards any unread events, leaving pending sends untouched.
    pub fn drain(&mut self) -> std::vec::Drain<'_, T> {
        self.published.drain(..)
    }

    /// Publishes all pending events and discards the previous published batch.
    pub fn update(&mut self) {
        self.published.clear();
        std::mem::swap(&mut self.published, &mut self.pending);
    }
}
