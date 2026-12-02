mod arguments;
mod preview;

use std::process::ExitCode;

use engine::{ConvertOptions, GlyphArt};

use crate::arguments::{Arguments, USAGE};

fn main() -> ExitCode {
    let arguments = match Arguments::parse(std::env::args().skip(1)) {
        Ok(arguments) => arguments,
        Err(message) => {
            eprintln!("{message}\n\n{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    match run(&arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run(arguments: &Arguments) -> Result<(), String> {
    let input = arguments.input.display();
    let image = engine::image::open(&arguments.input)
        .map_err(|error| format!("cannot read {input}: {error}"))?
        .to_rgba8();
    let options = options_for(arguments, &image);
    let art = engine::convert_image(&image, &options)
        .map_err(|error| format!("cannot convert {input}: {error}"))?;
    art.save(&arguments.output).map_err(|error| {
        format!("cannot write {}: {error}", arguments.output.display())
    })?;
    report(&art, &options);
    if let Some(path) = &arguments.preview {
        preview::save(&art, path)
            .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    }
    Ok(())
}

fn options_for(
    arguments: &Arguments,
    image: &engine::image::RgbaImage,
) -> ConvertOptions {
    let mut options = ConvertOptions::for_image(image);
    if let Some(columns) = arguments.columns {
        options.columns = columns;
    }
    if let Some(characters) = &arguments.characters {
        options.characters.clone_from(characters);
    }
    if let Some(brighten) = arguments.brighten {
        options.brighten = brighten;
    }
    if let Some(glow) = arguments.glow {
        options.glow = glow;
    }
    if let Some(matching) = arguments.matching {
        options.matching = matching;
    }
    if let Some(detail) = arguments.detail {
        options.detail = detail;
    }
    if let Some(edges) = arguments.edges {
        options.edges = edges;
    }
    options
}

fn report(art: &GlyphArt, options: &ConvertOptions) {
    let glyph_count = art.frames()[0].glyphs.len();
    println!("{glyph_count} glyphs, {} columns", options.columns);
}
