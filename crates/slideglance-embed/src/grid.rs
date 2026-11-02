//! A slide area's grid layout: the deck's slides as previews in the area, scrolled, picked and
//! moved through by key. The drawing, the scroll and the input are the canvas's
//! ([`slideglance_canvas::Grid`]); this holds what a view keeps of them between frames and the
//! events they produce.

use slideglance_canvas::{GridCell, GridSize, GridState, GridStyle};

use crate::ViewEvent;

/// What a slide area shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layout {
    /// One slide fitted to the area; the view's mode says what input does.
    #[default]
    Slide,
    /// Every slide as a preview in a scrolled grid.
    Grid,
}

impl Layout {
    /// The name the page uses for the layout.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Layout::Slide => "slide",
            Layout::Grid => "grid",
        }
    }

    /// The layout the page's `name` stands for.
    ///
    /// # Errors
    ///
    /// The name is not one of `"slide"` and `"grid"`.
    pub fn parse(name: &str) -> Result<Layout, String> {
        match name {
            "slide" => Ok(Layout::Slide),
            "grid" => Ok(Layout::Grid),
            other => Err(format!("no layout {other:?}")),
        }
    }
}

/// How a grid behaves apart from how it looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridOptions {
    /// Whether picking a slide ends the grid layout and shows the slide picked.
    pub pick_returns_to_slide: bool,
    /// Whether the previews carry their numbers.
    pub numbers: bool,
}

impl Default for GridOptions {
    fn default() -> Self {
        GridOptions {
            pick_returns_to_slide: true,
            numbers: false,
        }
    }
}

/// What a view keeps for its grid layout.
#[derive(Debug)]
pub struct GridView {
    pub(crate) size: GridSize,
    pub(crate) style: GridStyle,
    pub(crate) options: GridOptions,
    pub(crate) labels: Vec<String>,
    pub(crate) state: GridState,
    /// The previews on the screen at the last frame of the grid layout.
    pub(crate) cells: Vec<GridCell>,
    /// The slide whose preview the pointer was last over.
    pub(crate) hovered: Option<usize>,
    /// Events the page's calls produced, told with the next frame's.
    pub(crate) queued: Vec<ViewEvent>,
}

impl Default for GridView {
    fn default() -> Self {
        GridView {
            size: GridSize::Medium,
            style: GridStyle::default(),
            options: GridOptions::default(),
            labels: Vec::new(),
            state: GridState::default(),
            cells: Vec::new(),
            hovered: None,
            queued: Vec::new(),
        }
    }
}

impl GridView {
    /// How wide the previews are.
    pub fn set_size(&mut self, size: GridSize) {
        self.size = size;
    }

    /// The colours the grid is drawn in.
    pub fn set_style(&mut self, style: GridStyle) {
        self.style = style;
    }

    /// The colours the grid is drawn in.
    #[must_use]
    pub fn style(&self) -> GridStyle {
        self.style
    }

    /// How the grid behaves.
    pub fn set_options(&mut self, options: GridOptions) {
        self.options = options;
    }

    /// How the grid behaves.
    #[must_use]
    pub fn options(&self) -> GridOptions {
        self.options
    }

    /// The names assistive technology reads for the previews, by slide.
    pub fn set_labels(&mut self, labels: Vec<String>) {
        self.labels = labels;
    }

    /// The previews on the screen at the last frame of the grid layout.
    #[must_use]
    pub fn cells(&self) -> &[GridCell] {
        &self.cells
    }

    /// How many previews a row held at the last frame of the grid layout; 0 before one.
    #[must_use]
    pub fn columns(&self) -> usize {
        self.state.columns()
    }

    /// Scrolls the grid, in its next frame, no farther than it takes to show the slide at `index`.
    pub fn reveal(&mut self, index: usize) {
        self.state.reveal(index);
    }
}
