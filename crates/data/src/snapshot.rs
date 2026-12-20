use std::ops::Deref;
use std::sync::Arc;

pub struct Snapshot<D: 'static, T: ?Sized + 'static> {
    data: Arc<D>,
    index: usize,
    get: fn(&D, usize) -> &T,
}

impl<D, T: ?Sized> Snapshot<D, T> {
    pub fn new(data: Arc<D>, index: usize, get: fn(&D, usize) -> &T) -> Snapshot<D, T> {
        Snapshot { data, index, get }
    }
}

impl<D, T: ?Sized> Clone for Snapshot<D, T> {
    fn clone(&self) -> Snapshot<D, T> {
        Snapshot {
            data: self.data.clone(),
            index: self.index,
            get: self.get,
        }
    }
}

impl<D, T: ?Sized> Deref for Snapshot<D, T> {
    type Target = T;

    fn deref(&self) -> &T {
        (self.get)(&self.data, self.index)
    }
}
