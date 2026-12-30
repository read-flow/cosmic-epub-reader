//! State for an embeddable paginated reader. The host owns file selection
//! and reading-position storage.

use std::cell::Cell;
use std::cell::RefCell;
use std::path::Path;
use std::sync::Arc;

use cosmic::Element;
use cosmic::iced::font;
use cosmic::theme;
use cosmic::widget;
use cosmic_reader_layout::measure::BlockMeasurer;
use cosmic_reader_layout::page_view::DualPageMode;
use cosmic_reader_layout::page_view::PageView;
use cosmic_reader_layout::page_view::PageViewMessage;
use cosmic_reader_layout::page_view::page_text_size;
use cosmic_reader_layout::pagination::BlockCut;
use cosmic_reader_layout::pagination::PageAnchor;
use cosmic_reader_layout::pagination::PageTurn;
use cosmic_reader_layout::pagination::PaginationLayout;
use cosmic_reader_layout::pagination::last_spread;
use cosmic_reader_layout::pagination::page_turn;
use cosmic_reader_layout::pagination::paginate_blocks;
use cosmic_reader_layout::render::BlockHighlight;
use cosmic_reader_layout::render::FontSettings;
use cosmic_reader_layout::render::RenderContext;
use epub::EpubDocument;
use epub::Locator;
use epub::NavEntry;

use crate::EpubChapter;
use crate::load_epub_chapters;
use crate::load_linked_chapter;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Position {
    pub chapter_href: String,
    pub cfi: String,
    pub block: usize,
    pub cut: BlockCut,
    /// Whether `cut` counts characters as positions saved before inline
    /// images did: without the images (see [`cosmic_reader_layout::pagination::legacy_image_cut`]).
    pub legacy_image_offsets: bool,
}

/// Loaded book data suitable for handing from a worker to the UI thread.
#[derive(Clone)]
pub struct LoadedBook {
    title: String,
    chapters: Vec<EpubChapter>,
    document: Arc<EpubDocument>,
}

impl std::fmt::Debug for LoadedBook {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoadedBook")
            .field("title", &self.title)
            .finish_non_exhaustive()
    }
}

impl LoadedBook {
    pub fn open(path: &Path) -> Result<Self, epub::EpubError> {
        let (title, chapters, document) = load_epub_chapters(path)?;
        Ok(Self {
            title,
            chapters,
            document: Arc::new(document),
        })
    }
}

pub struct Reader {
    title: String,
    document: Arc<EpubDocument>,
    chapters: Vec<EpubChapter>,
    chapter: usize,
    linear_chapters: usize,
    return_from_link: Option<(usize, PageAnchor)>,
    toc: Vec<NavEntry>,
    anchor: PageAnchor,
    font_size: f32,
    spread: DualPageMode,
    fonts: FontSettings,
    justify: bool,
    margin: f32,
    layout: Option<PaginationLayout>,
    viewport: Cell<(f32, f32)>,
    page_area: Cell<(f32, f32)>,
    measurer: RefCell<BlockMeasurer>,
}

impl Reader {
    /// Load a book and its initial position. Call on a blocking thread.
    pub fn open(path: &Path, position: Option<Position>) -> Result<Self, epub::EpubError> {
        Ok(Self::from_loaded(path, LoadedBook::open(path)?, position))
    }

    pub fn from_loaded(path: &Path, book: LoadedBook, position: Option<Position>) -> Self {
        let LoadedBook {
            mut title,
            chapters,
            document,
        } = book;
        if title.is_empty() {
            title = path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
        }
        let toc = if document.nav().is_empty() {
            chapters
                .iter()
                .map(|chapter| NavEntry {
                    href: chapter.href.clone(),
                    label: chapter.label.clone(),
                    depth: 0,
                })
                .collect()
        } else {
            document.nav().to_vec()
        };
        let mut reader = Self {
            title,
            document,
            linear_chapters: chapters.len(),
            chapters,
            chapter: 0,
            return_from_link: None,
            toc,
            anchor: PageAnchor::default(),
            font_size: 16.0,
            spread: DualPageMode::Auto,
            fonts: Self::default_fonts(),
            justify: false,
            margin: 16.0,
            layout: None,
            viewport: Cell::default(),
            page_area: Cell::default(),
            measurer: RefCell::default(),
        };
        if let Some(position) = position
            && let Some(locator) = Locator::from_cfi(&position.cfi)
            && reader.open_target(&position.chapter_href)
        {
            let chapter = &reader.chapters[reader.chapter];
            reader.anchor = PageAnchor {
                block: if locator.node_path.is_empty() {
                    position.block.min(chapter.blocks().len().saturating_sub(1))
                } else {
                    chapter.block_index_for_path(&locator.node_path)
                },
                cut: position.cut,
            };
            if let Some(block) = chapter.blocks().get(reader.anchor.block) {
                if position.legacy_image_offsets {
                    reader.anchor.cut = cosmic_reader_layout::pagination::legacy_image_cut(
                        block,
                        reader.anchor.cut,
                    );
                }
                reader.anchor.cut =
                    cosmic_reader_layout::pagination::normalize_cut(block, reader.anchor.cut);
            }
        }
        reader
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn toc(&self) -> &[NavEntry] {
        &self.toc
    }

    pub fn chapter_href(&self) -> Option<&str> {
        self.chapters
            .get(self.chapter)
            .map(|chapter| chapter.href.as_str())
    }

    pub fn position(&self) -> Option<Position> {
        let chapter = self.chapters.get(self.chapter)?;
        Some(Position {
            chapter_href: chapter.href.clone(),
            block: self.anchor.block,
            cfi: chapter
                .locator(self.chapter, self.anchor.block)
                .to_cfi(None),
            cut: self.anchor.cut,
            legacy_image_offsets: false,
        })
    }

    pub fn font_size(&self) -> f32 {
        self.font_size
    }

    pub fn set_font_size(&mut self, size: f32) {
        self.font_size = size.clamp(12.0, 24.0);
        self.layout = None;
    }

    pub fn spread(&self) -> DualPageMode {
        self.spread
    }

    pub fn set_spread(&mut self, spread: DualPageMode) {
        self.spread = spread;
        self.layout = None;
    }

    pub fn fonts(&self) -> FontSettings {
        self.fonts
    }

    pub fn set_fonts(&mut self, fonts: FontSettings) {
        self.fonts = fonts;
        self.layout = None;
    }

    pub fn justify(&self) -> bool {
        self.justify
    }

    pub fn set_justify(&mut self, justify: bool) {
        self.justify = justify;
        self.layout = None;
    }

    pub fn margin(&self) -> f32 {
        self.margin
    }

    pub fn set_margin(&mut self, margin: f32) {
        self.margin = margin.clamp(0.0, 128.0);
        self.layout = None;
    }

    pub fn select_nav(&mut self, index: usize) {
        if let Some(entry) = self.toc().get(index) {
            self.open_target(&entry.href.clone());
        }
    }

    pub fn follow_link(&mut self, href: &str) {
        let Some(chapter) = self.chapters.get(self.chapter) else {
            return;
        };
        let resolved = if href.starts_with('#') {
            format!("{}{href}", chapter.href)
        } else {
            cosmic_reader_layout::content::resolve_href(
                cosmic_reader_layout::content::base_dir(&chapter.href),
                href,
            )
        };
        self.open_target(&resolved);
    }

    fn open_target(&mut self, target: &str) -> bool {
        let (href, fragment) = target.split_once('#').unwrap_or((target, ""));
        let chapter = if let Some(chapter) = self
            .chapters
            .iter()
            .position(|chapter| chapter.href == href)
        {
            chapter
        } else if let Ok(chapter) = load_linked_chapter(&self.document, href) {
            let index = self.chapters.len();
            self.chapters.push(chapter);
            index
        } else {
            return false;
        };
        if chapter < self.linear_chapters {
            self.return_from_link = None;
        } else if self.chapter < self.linear_chapters {
            self.return_from_link = Some((self.chapter, self.anchor));
        }
        self.chapter = chapter;
        let block = self.chapters[chapter]
            .block_for_fragment(fragment)
            .unwrap_or_default();
        self.anchor = PageAnchor {
            block,
            cut: BlockCut::default(),
        };
        self.layout = None;
        true
    }

    fn default_fonts() -> FontSettings {
        FontSettings {
            regular: cosmic::font::Font {
                family: font::Family::Serif,
                ..cosmic::font::Font::default()
            },
            mono: cosmic::font::mono(),
        }
    }

    fn context(
        chapter: &EpubChapter,
        font_size: f32,
        content_width: f32,
        max_image_height: f32,
        fonts: FontSettings,
        justify: bool,
    ) -> RenderContext<'_> {
        RenderContext {
            justify_paragraphs: justify,
            font_size,
            content_width,
            copy_code_label: || "Copy code".into(),
            open_image_label: || "Open image".into(),
            open_link_label: || "Open link".into(),
            fonts,
            max_image_height,
            image_handles: chapter.image_handles(),
            inline_image_handles: chapter.inline_image_handles(),
        }
    }

    fn dimensions(&self) -> Option<(f32, f32, f32)> {
        let area = self.page_area.get();
        if area.0 <= 0.0 || area.1 <= 0.0 {
            return None;
        }
        let gap = theme::active().cosmic().spacing.space_xxs as f32;
        let (width, height) =
            page_text_size(area, self.spread.is_dual(self.viewport.get().0), gap, 16.0);
        Some((width, height, gap))
    }

    fn layout(&mut self) -> Option<&PaginationLayout> {
        let (width, height, gap) = self.dimensions()?;
        let chapter = self.chapters.get(self.chapter)?;
        if !self.layout.as_ref().is_some_and(|layout| {
            (layout.page_width - width).abs() <= 1.0 && (layout.page_height - height).abs() <= 1.0
        }) {
            self.layout = Some(paginate_blocks(
                chapter.blocks(),
                height,
                width,
                gap,
                &Self::context(
                    chapter,
                    self.font_size,
                    width,
                    height,
                    self.fonts,
                    self.justify,
                ),
                self.measurer.get_mut(),
            ));
        }
        self.layout.as_ref()
    }

    pub fn turn_page(&mut self, forward: bool) {
        let step = self.spread.step(self.viewport.get().0);
        let anchor = self.anchor;
        let chapter = self.chapter;
        let chapter_count = self.linear_chapters;
        let Some(layout) = self.layout() else { return };
        let current = layout.page_at(anchor);
        let turn = page_turn(
            current,
            layout.pages.len(),
            step,
            chapter,
            chapter_count,
            forward,
        );
        if chapter >= chapter_count && !matches!(turn, PageTurn::Page(_)) {
            if let Some((chapter, anchor)) = self.return_from_link.take() {
                self.chapter = chapter;
                self.anchor = anchor;
                self.layout = None;
            }
            return;
        }
        match turn {
            PageTurn::Page(index) => self.anchor = layout.pages[index].anchor(),
            PageTurn::NextChapter => {
                self.chapter += 1;
                self.anchor = PageAnchor::default();
                self.layout = None;
            }
            PageTurn::PreviousChapter => {
                self.chapter -= 1;
                self.layout = None;
                if let Some(layout) = self.layout() {
                    self.anchor = layout.pages[last_spread(layout.pages.len(), step)].anchor();
                }
            }
            PageTurn::Stay => {}
        }
    }

    pub fn view(&self) -> Element<'_, PageViewMessage> {
        let Some(chapter) = self.chapters.get(self.chapter) else {
            return widget::text::body("This EPUB has no readable chapters.").into();
        };
        // `PageView` overrides `content_width` per page, so the value only
        // matters before the first area is known; use the current page width.
        let content_width = self.dimensions().map_or(0.0, |(width, _, _)| width);
        PageView {
            blocks: chapter.blocks(),
            context: Self::context(
                chapter,
                self.font_size,
                content_width,
                0.0,
                self.fonts,
                self.justify,
            ),
            layout: self.layout.as_ref(),
            current_page: 0,
            pending_anchor: Some(self.anchor),
            page_margin: self.margin,
            spread: self.spread,
            viewport_size: &self.viewport,
            page_area: &self.page_area,
            measurer: &self.measurer,
        }
        .view(|_| BlockHighlight::None)
    }
}

#[cfg(test)]
mod tests {
    use cosmic_reader_layout::ContentBlock;

    use super::*;

    fn showcase() -> &'static Path {
        epub_fixtures::showcase_epub()
    }

    /// The showcase, opened at its contents entry `label`.
    fn showcase_at(label: &str) -> Reader {
        let mut reader = Reader::open(showcase(), None).expect("open the showcase");
        let index = reader
            .toc()
            .iter()
            .position(|entry| entry.label == label)
            .unwrap_or_else(|| panic!("{label} missing from the contents"));
        reader.select_nav(index);
        reader
    }

    fn current_chapter(reader: &Reader) -> &EpubChapter {
        &reader.chapters[reader.chapter]
    }

    #[test]
    fn legacy_positions_skip_inline_images_their_offsets_did_not_count() {
        let reader = showcase_at("Inline images");
        let chapter = current_chapter(&reader);
        let (block, glyph) = chapter
            .blocks()
            .iter()
            .enumerate()
            .find_map(|(index, block)| match block {
                ContentBlock::Paragraph { text, .. } if text.contains("Na\u{fffc}al") => {
                    Some((index, text.chars().position(|c| c == '\u{fffc}')?))
                }
                _ => None,
            })
            .expect("a paragraph with a glyph image inside a word");
        let position = |legacy_image_offsets, char_offset| Position {
            chapter_href: chapter.href.clone(),
            cfi: chapter.locator(reader.chapter, block).to_cfi(None),
            block,
            cut: BlockCut {
                child: 0,
                char_offset,
            },
            legacy_image_offsets,
        };

        // "al" after the glyph: the old offset skipped the image.
        let reopened = Reader::open(showcase(), Some(position(true, glyph))).unwrap();
        assert_eq!(reopened.position(), Some(position(false, glyph + 1)));
        let reopened = Reader::open(showcase(), Some(position(false, glyph + 1))).unwrap();
        assert_eq!(reopened.position(), Some(position(false, glyph + 1)));
    }

    #[test]
    fn footnote_and_backlink_preserve_their_targets() {
        let mut reader = showcase_at("Notes");
        reader.follow_link("#fn1");
        let note = current_chapter(&reader).block_for_fragment("fn1");
        assert_eq!(reader.position().map(|p| p.block), note);
        reader.follow_link("#ref1");
        let reference = current_chapter(&reader).block_for_fragment("ref1");
        let position = reader.position().unwrap();
        assert_eq!(Some(position.block), reference);

        let reopened = Reader::open(showcase(), Some(position.clone())).unwrap();
        assert_eq!(reopened.position(), Some(position));
    }

    #[test]
    fn turning_past_linear_spine_stays_in_the_linear_spine_after_following_an_appendix() {
        let mut reader = showcase_at("Links inside the book");
        reader.viewport.set((800.0, 600.0));
        reader.page_area.set((600.0, 500.0));
        let links = reader.chapter;

        reader.follow_link("appendix.xhtml");
        assert!(reader.chapter_href().unwrap().ends_with("appendix.xhtml"));
        assert!(reader.chapter >= reader.linear_chapters);
        reader.turn_page(false);
        assert_eq!(reader.chapter, links);
        reader.turn_page(true);
        assert!(reader.chapter < reader.linear_chapters);
    }

    #[test]
    fn paging_forward_visits_every_linear_chapter_in_order() {
        let mut reader = Reader::open(showcase(), None).unwrap();
        reader.viewport.set((800.0, 600.0));
        reader.page_area.set((600.0, 500.0));
        let mut visited = vec![reader.chapter];
        for _ in 0..500 {
            let before = reader.position();
            reader.turn_page(true);
            if reader.position() == before {
                break;
            }
            if visited.last() != Some(&reader.chapter) {
                visited.push(reader.chapter);
            }
        }
        assert_eq!(visited, (0..reader.linear_chapters).collect::<Vec<_>>());
    }

    #[test]
    fn default_fonts_are_serif_prose_and_the_system_monospace() {
        let reader = Reader::open(showcase(), None).expect("open the showcase");
        assert_eq!(
            reader.fonts(),
            FontSettings {
                regular: cosmic::font::Font {
                    family: font::Family::Serif,
                    ..cosmic::font::Font::default()
                },
                mono: cosmic::font::mono(),
            }
        );
    }

    #[test]
    fn default_view_settings_are_unjustified_with_a_16px_margin() {
        let reader = Reader::open(showcase(), None).expect("open the showcase");
        assert!(!reader.justify());
        assert_eq!(reader.margin(), 16.0);
    }

    #[test]
    fn changing_fonts_invalidates_the_layout() {
        let mut reader = Reader::open(showcase(), None).expect("open the showcase");
        reader.viewport.set((800.0, 600.0));
        reader.page_area.set((600.0, 500.0));
        assert!(reader.layout().is_some());
        let fonts = FontSettings {
            regular: cosmic::font::Font::with_name("DejaVu Serif"),
            mono: cosmic::font::Font::with_name("DejaVu Sans Mono"),
        };
        reader.set_fonts(fonts);
        assert_eq!(reader.fonts(), fonts);
        assert!(reader.layout.is_none());
    }

    #[test]
    fn changing_justification_and_margin_invalidates_the_layout() {
        let mut reader = Reader::open(showcase(), None).expect("open the showcase");
        reader.viewport.set((800.0, 600.0));
        reader.page_area.set((600.0, 500.0));
        assert!(reader.layout().is_some());
        reader.set_justify(true);
        assert!(reader.justify());
        assert!(reader.layout.is_none());
        assert!(reader.layout().is_some());
        reader.set_margin(32.0);
        assert_eq!(reader.margin(), 32.0);
        assert!(reader.layout.is_none());
    }

    #[test]
    fn margin_is_clamped_to_the_slider_range() {
        let mut reader = Reader::open(showcase(), None).expect("open the showcase");
        reader.set_margin(500.0);
        assert_eq!(reader.margin(), 128.0);
        reader.set_margin(-5.0);
        assert_eq!(reader.margin(), 0.0);
    }

    #[test]
    fn context_carries_the_readers_fonts_and_justification() {
        let mut reader = Reader::open(showcase(), None).expect("open the showcase");
        let fonts = FontSettings {
            regular: cosmic::font::Font::with_name("DejaVu Serif"),
            mono: cosmic::font::Font::with_name("DejaVu Sans Mono"),
        };
        reader.set_fonts(fonts);
        reader.set_justify(true);
        let chapter = current_chapter(&reader);
        let context = Reader::context(
            chapter,
            reader.font_size(),
            0.0,
            0.0,
            reader.fonts(),
            reader.justify(),
        );
        assert_eq!(context.fonts, fonts);
        assert!(context.justify_paragraphs);
    }
}
