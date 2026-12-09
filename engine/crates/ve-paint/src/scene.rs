//! DisplayList to vello::Scene. Owned by the paint agent.

use crate::DisplayList;

pub fn build_scene(_list: &DisplayList) -> vello::Scene {
    vello::Scene::new()
}
