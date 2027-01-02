pub(crate) fn remove(dragons: &mut super::DragonSet, id: u32) -> bool {
    let Some(dragon) = dragons.get(id) else {
        return false;
    };
    let join = dragon.join;
    let Some(dragon) = dragons.list.extract(join) else {
        return false;
    };
    dragons.retire_extracted(id, join);
    drop(dragon);
    true
}
