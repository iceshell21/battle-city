use super::*;

#[test]
fn test_allocates_ids_without_reuse() {
    let mut ids = IdAllocator::new();
    assert_eq!(ids.next_id(), 1);
    assert_eq!(ids.next_id(), 2);
    assert_eq!(ids.next_id(), 3);
}

#[test]
fn test_restarts_per_allocator() {
    let mut first = IdAllocator::new();
    assert_eq!(first.next_id(), 1);
    let mut second = IdAllocator::new();
    assert_eq!(second.next_id(), 1);
}
