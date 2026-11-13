//! What one frame of editing a Properties section asks for.

/// What one frame of editing asks for.
#[derive(Default)]
pub(super) struct Outcome {
    /// Something changed in the draft.
    pub(super) edited: bool,
    /// A discrete change: send now.
    pub(super) commit: bool,
    /// A number field was released (drag ended or focus lost).
    pub(super) released: bool,
    /// Where the number fields are (tests drag them).
    #[cfg(test)]
    pub(super) marks: Vec<(String, egui::Rect)>,
}

impl Outcome {
    /// Records where a widget is (tests click on it); nothing else.
    pub(super) fn mark(&mut self, name: String, response: &egui::Response) {
        #[cfg(test)]
        self.marks.push((name, response.rect));
        #[cfg(not(test))]
        let _ = (name, response);
    }

    pub(super) fn field(&mut self, name: String, response: &egui::Response) {
        #[cfg(test)]
        self.marks.push((name, response.rect));
        #[cfg(not(test))]
        drop(name);
        self.edited |= response.changed();
        self.released |= response.drag_stopped() || response.lost_focus();
    }
}
