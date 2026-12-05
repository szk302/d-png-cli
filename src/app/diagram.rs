//! The diagram use cases (spec 5-8): `read`, `write`, `expand` and
//! `validate`. Input arrives as bytes, results leave as values; reading
//! files, printing and exit codes belong to the caller.
use crate::{
    app::{libraries::Libraries, ports::Renderer},
    domain::{
        check,
        compact::{self, Compacted, KeptImage},
        diagnostic::{Code, Diagnostic, Diagnostics, Failed},
        diagram, drawio_png,
        expand::{self, ExpandedRef},
        fonts::FontPolicy,
    },
};

/// A diagram with its references expanded and checked.
#[derive(Clone, Debug)]
pub struct Expanded {
    pub xml: String,
    pub pages: usize,
    pub cells: usize,
    pub expanded: Vec<ExpandedRef>,
    /// How the references use their entries (spec 4.3), such as `REF_GROUP_LABEL`.
    pub warnings: Vec<Diagnostic>,
}

/// Expands the references of a diagram given as XML or `.drawio.png`, checks
/// the result, and applies the font policy (spec 6). Errors after the
/// expansion keep its warnings.
pub fn expand(
    input: &[u8],
    fonts: Option<&FontPolicy>,
    libraries: &Libraries<'_>,
) -> Result<Expanded, Failed> {
    let xml = diagram::decode(input)?;
    let references = expand::references(&xml)?;
    let resolved = libraries.resolve(&references)?;
    let expansion = expand::expand(&xml, &resolved)?;
    let failed = |errors: Diagnostics| Failed {
        errors,
        warnings: expansion.warnings.clone(),
    };
    let summary = check::check(&expansion.xml).map_err(failed)?;
    let xml = match fonts {
        Some(policy) => policy
            .apply(&expansion.xml)
            .map_err(|e| failed(Diagnostic::from_error(Code::XmlStructure, &e).into()))?,
        None => expansion.xml,
    };
    Ok(Expanded {
        xml,
        pages: summary.pages,
        cells: summary.cells,
        expanded: expansion.expanded,
        warnings: expansion.warnings,
    })
}

/// What `validate` found (spec 8).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Validation {
    pub pages: usize,
    pub cells: usize,
    pub refs: usize,
    pub warnings: Vec<Diagnostic>,
}

pub fn validate(input: &[u8], libraries: &Libraries<'_>) -> Result<Validation, Failed> {
    let expanded = expand(input, None, libraries)?;
    Ok(Validation {
        pages: expanded.pages,
        cells: expanded.cells,
        refs: expanded.expanded.len(),
        warnings: expanded.warnings,
    })
}

/// Where the pixels of a written PNG come from.
pub enum Pixels<'a> {
    /// Render a page.
    Render {
        renderer: &'a dyn Renderer,
        allow_network: bool,
    },
    /// Keep these PNG pixels, or a transparent 1x1 image, without rendering
    /// (`--metadata-only`).
    Keep(Option<&'a [u8]>),
}

pub struct WriteRequest<'a> {
    pub input: &'a [u8],
    /// 1-based page to render.
    pub page: usize,
    pub fonts: Option<&'a FontPolicy>,
    pub pixels: Pixels<'a>,
}

#[derive(Clone, Debug)]
pub struct Written {
    pub png: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub page: usize,
    pub pages: usize,
    pub expanded: Vec<ExpandedRef>,
    /// The expansion's warnings (spec 4.3), also reported when saving fails.
    pub expansion_warnings: Vec<Diagnostic>,
    /// The pixels were kept, not rendered from the diagram (`--metadata-only`).
    pub kept: bool,
}

impl Written {
    /// The warnings about the written PNG: the expansion's, and
    /// METADATA_ONLY when the pixels were kept, at most 100 in all.
    pub fn warnings(&self) -> Vec<Diagnostic> {
        let mut warnings = self.expansion_warnings.clone();
        if self.kept {
            // METADATA_ONLY is always among them.
            warnings.truncate(Diagnostics::LIMIT - 1);
            warnings.push(Diagnostic::new(
                Code::MetadataOnly,
                "the PNG pixels are not rendered from this diagram (--metadata-only)",
            ));
        }
        warnings
    }
}

/// Expands, checks, renders and embeds a diagram (spec 5). Errors after the
/// expansion keep its warnings.
pub fn write(request: WriteRequest<'_>, libraries: &Libraries<'_>) -> Result<Written, Failed> {
    let expanded = expand(request.input, request.fonts, libraries)?;
    let page = request.page;
    let kept = matches!(request.pixels, Pixels::Keep(_));
    let (png, (width, height)) = match embed(&expanded, page, request.pixels) {
        Ok(embedded) => embedded,
        Err(errors) => {
            return Err(Failed {
                errors,
                warnings: expanded.warnings,
            });
        }
    };
    Ok(Written {
        png,
        width,
        height,
        page,
        pages: expanded.pages,
        expanded: expanded.expanded,
        expansion_warnings: expanded.warnings,
        kept,
    })
}

/// The PNG of an expanded diagram, rendered or kept, with the diagram
/// embedded, and its width and height.
fn embed(
    expanded: &Expanded,
    page: usize,
    pixels: Pixels<'_>,
) -> Result<(Vec<u8>, (u32, u32)), Diagnostics> {
    if page == 0 || page > expanded.pages {
        return Err(Diagnostic::new(
            Code::Usage,
            format!(
                "--page {page} is out of range: the diagram has {} page(s)",
                expanded.pages
            ),
        )
        .into());
    }
    let pixels = match pixels {
        Pixels::Render {
            renderer,
            allow_network,
        } => renderer.render(&expanded.xml, page, allow_network)?,
        Pixels::Keep(Some(bytes)) => {
            drawio_png::validate(bytes)
                .map_err(|e| Diagnostics::from(Diagnostic::from_error(Code::PngInvalid, &e)))?;
            bytes.to_vec()
        }
        Pixels::Keep(None) => drawio_png::transparent()
            .map_err(|e| Diagnostics::from(Diagnostic::from_error(Code::RenderFailed, &e)))?,
    };
    let png = drawio_png::embed(&pixels, &expanded.xml)
        .map_err(|e| Diagnostics::from(Diagnostic::from_error(Code::PngInvalid, &e)))?;
    let size = drawio_png::dimensions(&png)
        .map_err(|e| Diagnostics::from(Diagnostic::from_error(Code::PngInvalid, &e)))?;
    Ok((png, size))
}

/// The XML for an agent to edit (spec 7).
#[derive(Clone, Debug)]
pub struct Read {
    pub xml: String,
    pub pages: usize,
    pub compacted: Vec<Compacted>,
    pub kept: Vec<KeptImage>,
}

/// Library images in the diagram become fingerprinted references; `raw`
/// returns the stored XML unchanged instead.
pub fn read(input: &[u8], raw: bool, libraries: &Libraries<'_>) -> Result<Read, Diagnostics> {
    if raw {
        let xml = diagram::decode_raw(input)?;
        return Ok(Read {
            pages: diagram::page_count(&xml),
            xml,
            compacted: Vec::new(),
            kept: Vec::new(),
        });
    }
    let xml = diagram::decode(input)?;
    let compaction = compact::compact(&xml, &libraries.images()?)?;
    Ok(Read {
        pages: diagram::page_count(&compaction.xml),
        xml: compaction.xml,
        compacted: compaction.compacted,
        kept: compaction.kept,
    })
}
