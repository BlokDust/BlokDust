/// The fewest of `items` that still fail: drops ever smaller runs of them while the rest does.
pub fn shrink<T: Clone>(mut items: Vec<T>, fails: impl Fn(&[T]) -> bool) -> Vec<T> {
    let mut run = items.len().div_ceil(2);
    while run > 0 {
        let mut at = 0;
        let mut dropped = false;
        while at < items.len() {
            let mut fewer = items.clone();
            fewer.drain(at..(at + run).min(items.len()));
            if fails(&fewer) {
                items = fewer;
                dropped = true;
            } else {
                at += run;
            }
        }
        if !dropped || run > 1 {
            run /= 2;
        }
    }
    items
}
