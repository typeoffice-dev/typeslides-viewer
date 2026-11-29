//! How edit mode's overlay is drawn: its colours, stroke widths, handle size and shape, and
//! whether the canvas paints it at all. A host with an interface of its own (an embedding app)
//! gives its own values, or takes only the overlay's geometry ([`OverlayStyle::painted`] false,
//! read from [`crate::CanvasOutput::overlay`]) and draws it itself. The default is the look the
//! viewer and the editor draw.

use egui::Color32;

/// How a handle is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandleShape {
    /// Resize handles square, rotation and connector-end handles round, adjust handles round:
    /// the default.
    Mixed,
    /// Every handle a square.
    Square,
    /// Every handle a circle.
    Round,
}

/// The colours, widths and sizes edit mode's overlay is drawn with ([`crate::Overlay`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OverlayStyle {
    /// Whether the canvas paints the overlay; without, it only hands back its geometry in
    /// [`crate::CanvasOutput::overlay`].
    pub painted: bool,
    /// The selection's boxes, the words' frame, handle outlines, a drag's marks.
    pub accent: Color32,
    /// The outline of elements wholly off the slide, connection sites, adjust handles' outlines.
    pub muted: Color32,
    /// The caret and an input method's composition underline.
    pub ink: Color32,
    /// The cells a drop would take where another item stands.
    pub taken: Color32,
    /// The fill of resize, rotation, connector-end handles and connection sites.
    pub handle_fill: Color32,
    /// The fill of adjust handles.
    pub adjust_fill: Color32,
    /// How see-through the moved pictures of a drag are drawn (0 clear to 255 opaque).
    pub ghost_alpha: u8,
    /// How strongly the accent fills the selected words, a marquee and free cells (0 to 1).
    pub selection_fill: f32,
    pub marquee_fill: f32,
    pub cells_fill: f32,
    /// Outlines, handle outlines, a connector and a dragged adjust outline.
    pub stroke: f32,
    /// The frame of the words being edited and of the cells a drop would take.
    pub frame_stroke: f32,
    /// The insertion line of a drop and the clause an input method converts.
    pub strong_stroke: f32,
    /// The length of a dash and of the gap after it, in screen points.
    pub dash: (f32, f32),
    /// The side of a handle, in screen points; presses take a handle within
    /// [`crate::HANDLE_REACH`] of its centre or its edge, whichever reaches farther.
    pub handle_size: f32,
    pub handle_shape: HandleShape,
    /// The radius of a connection site, in screen points.
    pub site_radius: f32,
    /// The colours linked text is marked with: a document variable's, a data read's and a
    /// computed value's (components-ui.md 「연결된 글자 표시」, the value chips' colours).
    pub linked_variable: Color32,
    pub linked_data: Color32,
    pub linked_computed: Color32,
    /// The smart guides drawn while a move is dragged.
    pub smart_guide: Color32,
    /// The tip beside the pointer while an element is moved, resized or turned: its fill, its
    /// edge and its words ([`crate::drag_tip`]).
    pub tip_fill: Color32,
    pub tip_edge: Color32,
    pub tip_text: Color32,
    /// How strongly a link's colour tints its text (0 to 1).
    pub linked_fill: f32,
}

impl Default for OverlayStyle {
    fn default() -> Self {
        OverlayStyle {
            painted: true,
            accent: Color32::from_rgb(0x1a, 0x73, 0xe8),
            muted: Color32::from_gray(0x80),
            ink: Color32::from_gray(0x10),
            taken: Color32::from_rgb(0xf5, 0x7c, 0x00),
            handle_fill: Color32::WHITE,
            adjust_fill: Color32::from_rgb(0xff, 0xd5, 0x00),
            ghost_alpha: 0xb0,
            selection_fill: 0.3,
            marquee_fill: 0.12,
            cells_fill: 0.25,
            stroke: 1.0,
            frame_stroke: 1.5,
            strong_stroke: 2.0,
            dash: (4.0, 3.0),
            handle_size: 7.0,
            handle_shape: HandleShape::Mixed,
            site_radius: 3.0,
            linked_variable: Color32::from_rgb(0x6d, 0x28, 0xd9),
            linked_data: Color32::from_rgb(0x15, 0x80, 0x3d),
            linked_computed: Color32::from_rgb(0x6b, 0x6b, 0x6b),
            // PowerPoint 16.114 drew them this colour over white, dashed 4 on and 3 off
            // (measured).
            smart_guide: Color32::from_rgb(0xc8, 0x91, 0x82),
            // PowerPoint 16.114's drag tip (measured).
            tip_fill: Color32::from_gray(0x23),
            tip_edge: Color32::from_gray(0x4f),
            tip_text: Color32::WHITE,
            linked_fill: 0.14,
        }
    }
}
