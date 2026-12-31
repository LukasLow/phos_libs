// Phos cannot store shared references. A signal is retained by its owning
// contexts and direct children. No pointers cross the language boundary.
use std::collections::BTreeMap;
use std::sync::Mutex;

struct Signal {
    parent: u64,
    owners: usize,
    cancelled: bool,
    checked: u64,
    binding: Option<(String, String)>,
    nearest_binding: u64,
}

struct Tree {
    last: u64,
    // At most one cancellation per allocated ID. A change invalidates every
    // negative cache entry, including ones in other trees.
    epoch: u64,
    nodes: BTreeMap<u64, Signal>,
}

static TREE: Mutex<Tree> = Mutex::new(Tree {
    last: 0,
    epoch: 0,
    nodes: BTreeMap::new(),
});

pub fn create(parent: u64, binding: Option<(String, String)>) -> u64 {
    let mut tree = TREE.lock().unwrap();
    let id = tree.last.checked_add(1).expect("context signal exhausted");
    let (cancelled, checked, inherited) = if parent == 0 {
        (false, tree.epoch, 0)
    } else if let Some(node) = tree.nodes.get_mut(&parent) {
        node.owners += 1;
        (node.cancelled, node.checked, node.nearest_binding)
    } else {
        // Never install a forward edge, even for an invalid alpha handle.
        return 0;
    };
    tree.last = id;
    let nearest_binding = if binding.is_some() { id } else { inherited };
    tree.nodes.insert(
        id,
        Signal {
            parent,
            owners: 1,
            cancelled,
            checked,
            binding,
            nearest_binding,
        },
    );
    id
}

pub fn retain(id: u64) -> u64 {
    if let Some(node) = TREE.lock().unwrap().nodes.get_mut(&id) {
        node.owners += 1;
        return id;
    }
    0
}

pub fn release(mut id: u64) {
    let mut tree = TREE.lock().unwrap();
    // An escaping leaf may own the last reference to the entire chain.
    while let Some(node) = tree.nodes.get_mut(&id) {
        node.owners -= 1;
        if node.owners != 0 {
            break;
        }
        id = tree.nodes.remove(&id).unwrap().parent;
    }
}

pub fn cancel(id: u64) {
    let mut tree = TREE.lock().unwrap();
    if let Some(node) = tree.nodes.get_mut(&id) {
        if !node.cancelled {
            node.cancelled = true;
            tree.epoch += 1;
        }
    }
}

pub fn cancelled(id: u64) -> bool {
    let mut tree = TREE.lock().unwrap();
    let epoch = tree.epoch;
    let Some(leaf) = tree.nodes.get(&id) else {
        return true;
    };
    if leaf.cancelled || leaf.checked == epoch {
        return leaf.cancelled;
    }
    let mut parent = leaf.parent;
    let mut result = false;
    while parent != 0 {
        let Some(node) = tree.nodes.get(&parent) else {
            return true;
        };
        if node.cancelled || node.checked == epoch {
            result = node.cancelled;
            break;
        }
        parent = node.parent;
    }
    let leaf = tree.nodes.get_mut(&id).unwrap();
    leaf.checked = epoch;
    leaf.cancelled = result;
    result
}

pub fn value(mut id: u64, key: &str) -> Option<String> {
    let tree = TREE.lock().unwrap();
    while id != 0 {
        let node = tree.nodes.get(&id)?;
        if let Some((name, value)) = &node.binding {
            if name == key {
                return Some(value.clone());
            }
            id = node.parent;
        } else {
            id = node.nearest_binding;
        }
    }
    None
}
