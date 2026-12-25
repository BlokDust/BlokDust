//! An unstable sort whose order of equals is part of the engine's output: an Arpeggiator plays its
//! notes by their place, and notes of one pitch can differ in all else. It is the introsort of the
//! C++ library the engine's sound was first fixed with (libc++'s `std::sort`).

/// Runs shorter than this are sorted by insertion, which keeps equals in order.
const INSERTION: usize = 24;

pub fn sort_by_less<T: Copy>(items: &mut [T], less: impl Fn(&T, &T) -> bool) {
    let depth = 2 * items.len().checked_ilog2().unwrap_or(0);
    introsort(items, 0, false, depth, &less);
}

fn insertion_sort<T: Copy>(items: &mut [T], less: &impl Fn(&T, &T) -> bool) {
    insert_from(items, 1, usize::MAX, less);
}

/// Inserts the items from `start` on into the sorted ones before. False when it moved `limit` items
/// and there were more to look at.
fn insert_from<T: Copy>(
    items: &mut [T],
    start: usize,
    limit: usize,
    less: &impl Fn(&T, &T) -> bool,
) -> bool {
    let mut moved = 0;
    for next in start..items.len() {
        if !less(&items[next], &items[next - 1]) {
            continue;
        }
        let item = items[next];
        let mut at = next;
        while at > 0 && less(&item, &items[at - 1]) {
            items[at] = items[at - 1];
            at -= 1;
        }
        items[at] = item;
        moved += 1;
        if moved == limit {
            return next + 1 == items.len();
        }
    }
    true
}

/// Sorts what is nearly sorted; gives up, false, once it proves not to be.
fn finish_nearly_sorted<T: Copy>(items: &mut [T], less: &impl Fn(&T, &T) -> bool) -> bool {
    const MOVES: usize = 8;
    if items.len() <= 5 {
        insertion_sort(items, less);
        return true;
    }
    insertion_sort(&mut items[..3], less);
    insert_from(items, 3, MOVES, less)
}

/// Puts three items in order where they are.
fn order<T: Copy>(items: &mut [T], at: [usize; 3], less: &impl Fn(&T, &T) -> bool) {
    let mut three = at.map(|index| items[index]);
    insertion_sort(&mut three, less);
    for (index, item) in at.into_iter().zip(three) {
        items[index] = item;
    }
}

/// Sorts `items[start..]`. `follows`: the item before `start` is known to be no greater.
fn introsort<T: Copy>(
    items: &mut [T],
    mut start: usize,
    mut follows: bool,
    mut depth: u32,
    less: &impl Fn(&T, &T) -> bool,
) {
    let mut end = items.len();
    loop {
        let run = &mut items[start..end];
        if run.len() < INSERTION || depth == 0 {
            return insertion_sort(run, less);
        }
        depth -= 1;
        order(run, [run.len() / 2, 0, run.len() - 1], less);
        if follows && !less(&items[start - 1], &items[start]) {
            start += split_equals_left(&mut items[start..end], less);
            continue;
        }
        let (pivot, was_split) = split_equals_right(&mut items[start..end], less);
        let pivot = start + pivot;
        if was_split {
            let left = finish_nearly_sorted(&mut items[start..pivot], less);
            let right = finish_nearly_sorted(&mut items[pivot + 1..end], less);
            match (left, right) {
                (true, true) => return,
                (false, true) => {
                    end = pivot;
                    continue;
                }
                (true, false) => {
                    start = pivot + 1;
                    continue;
                }
                (false, false) => {}
            }
        }
        introsort(&mut items[..pivot], start, follows, depth, less);
        follows = true;
        start = pivot + 1;
    }
}

/// Splits around the first item, equals of it going right: its new place, and whether the items
/// were split already.
fn split_equals_right<T: Copy>(items: &mut [T], less: &impl Fn(&T, &T) -> bool) -> (usize, bool) {
    let pivot = items[0];
    let (mut left, mut right) = (1, items.len());
    while left < right && less(&items[left], &pivot) {
        left += 1;
    }
    let below = |items: &[T], left: usize, mut right: usize| {
        while left < right {
            right -= 1;
            if less(&items[right], &pivot) {
                break;
            }
        }
        right
    };
    right = below(items, left, right);
    let was_split = left >= right;
    while left < right {
        items.swap(left, right);
        left += 1;
        while less(&items[left], &pivot) {
            left += 1;
        }
        right = below(items, left, right);
    }
    items[0] = items[left - 1];
    items[left - 1] = pivot;
    (left - 1, was_split)
}

/// Splits around the first item, equals of it going left: how many are not greater.
fn split_equals_left<T: Copy>(items: &mut [T], less: &impl Fn(&T, &T) -> bool) -> usize {
    let pivot = items[0];
    let (mut left, mut right) = (1, items.len());
    loop {
        while left < right && !less(&pivot, &items[left]) {
            left += 1;
        }
        while left < right {
            right -= 1;
            if !less(&pivot, &items[right]) {
                break;
            }
        }
        if left >= right {
            break;
        }
        items.swap(left, right);
        left += 1;
    }
    items[0] = items[left - 1];
    items[left - 1] = pivot;
    left
}

#[cfg(test)]
mod tests {
    use super::sort_by_less;

    /// The hash is what the same lists give with libc++'s `std::sort`.
    #[test]
    fn leaves_equals_where_libcxx_does() {
        let mut seed = 1u32;
        let mut hash = 0xCBF2_9CE4_8422_2325u64;
        let less = |a: &(u32, u32), b: &(u32, u32)| a.0 < b.0;
        for round in 0..400 {
            for length in 0..=64 {
                for kinds in [1, 2, 5, 12, 1000] {
                    let mut list: Vec<(u32, u32)> = Vec::new();
                    for place in 0..length {
                        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                        list.push(((seed >> 16) % kinds, place));
                    }
                    if round % 4 == 1 {
                        sort_by_less(&mut list[..length as usize / 2], less);
                    }
                    sort_by_less(&mut list, less);
                    assert!(list.is_sorted_by_key(|item| item.0));
                    for (_, place) in list {
                        hash = (hash ^ u64::from(place)).wrapping_mul(0x100_0000_01B3);
                    }
                }
            }
        }
        assert_eq!(format!("{hash:016x}"), "ceed634f1eb778c3");
    }
}
