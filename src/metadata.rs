use std::{cell::RefCell, collections::HashMap, rc::Rc};

pub type PatientType = u8;

pub type MetadataStore = Rc<RefCell<HashMap<usize, PatientType>>>;

pub fn new_metadata_store() -> MetadataStore {
    Rc::new(RefCell::new(HashMap::new()))
}

pub fn get_type(store: &MetadataStore, event_id: usize) -> Option<PatientType> {
    store.borrow().get(&event_id).copied()
}

pub fn set_type(store: &MetadataStore, event_id: usize, patient_type: PatientType) {
    store.borrow_mut().insert(event_id, patient_type);
}
