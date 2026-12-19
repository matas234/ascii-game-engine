use std::path::PathBuf;

use crate::convert::Matching;

pub const USAGE: &str = "\
usage: image_converter <image.png> <art.json> [options]

  --columns N         width of the art in characters (default: image width / 4,
                      at most 320)
  --characters TEXT   characters to choose from (default: printable ASCII)
  --brighten AMOUNT   0 to 1: 0 keeps dark colours dark, 1 draws every glyph
                      at full brightness (default: 0)
  --glow AMOUNT       glow strength of the brightest cells, 0 for none
                      (default: 0.6)
  --match METHOD      density: shade by how much ink a character has
                      shape: also follow edges with / | _ (default: density)
  --detail N          add up to N glyphs off the grid where the image has detail
                      the grid misses (default: 0)
  --edges N           add up to N line characters along edges in the image
                      (default: 0)
  --preview PATH      also draw the art to a PNG (no glow)";

#[derive(Debug, Default, PartialEq)]
pub struct Arguments {
    pub input: PathBuf,
    pub output: PathBuf,
    pub columns: Option<u32>,
    pub characters: Option<String>,
    pub brighten: Option<f32>,
    pub glow: Option<f32>,
    pub matching: Option<Matching>,
    pub detail: Option<u32>,
    pub edges: Option<u32>,
    pub preview: Option<PathBuf>,
}

impl Arguments {
    pub fn parse(mut raw: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut arguments = Self::default();
        let mut paths = Vec::new();
        while let Some(argument) = raw.next() {
            if !argument.starts_with("--") {
                paths.push(PathBuf::from(argument));
                continue;
            }
            let value = raw
                .next()
                .ok_or_else(|| format!("{argument} needs a value"))?;
            arguments.set_option(&argument, value)?;
        }
        let [input, output] = <[PathBuf; 2]>::try_from(paths)
            .map_err(|_| "give one input image and one output file".to_owned())?;
        arguments.input = input;
        arguments.output = output;
        Ok(arguments)
    }

    fn set_option(&mut self, name: &str, value: String) -> Result<(), String> {
        match name {
            "--columns" => self.columns = Some(parse_columns(&value)?),
            "--characters" => self.characters = Some(value),
            "--brighten" => self.brighten = Some(parse_brighten(&value)?),
            "--glow" => self.glow = Some(parse_glow(&value)?),
            "--match" => self.matching = Some(parse_matching(&value)?),
            "--detail" => self.detail = Some(parse_count("--detail", &value)?),
            "--edges" => self.edges = Some(parse_count("--edges", &value)?),
            "--preview" => self.preview = Some(PathBuf::from(value)),
            _ => return Err(format!("unknown option {name}")),
        }
        Ok(())
    }
}

fn parse_columns(value: &str) -> Result<u32, String> {
    match value.parse() {
        Ok(columns) if columns > 0 => Ok(columns),
        _ => Err(format!(
            "--columns takes a whole number above 0, not {value:?}"
        )),
    }
}

fn parse_brighten(value: &str) -> Result<f32, String> {
    match value.parse() {
        Ok(amount) if (0.0..=1.0).contains(&amount) => Ok(amount),
        _ => Err(format!(
            "--brighten takes a number from 0 to 1, not {value:?}"
        )),
    }
}

fn parse_glow(value: &str) -> Result<f32, String> {
    match value.parse::<f32>() {
        Ok(amount) if amount >= 0.0 && amount.is_finite() => Ok(amount),
        _ => Err(format!("--glow takes a number of 0 or more, not {value:?}")),
    }
}

fn parse_matching(value: &str) -> Result<Matching, String> {
    match value {
        "density" => Ok(Matching::Density),
        "shape" => Ok(Matching::Shape),
        _ => Err(format!("--match takes density or shape, not {value:?}")),
    }
}

fn parse_count(option: &str, value: &str) -> Result<u32, String> {
    value
        .parse()
        .map_err(|_| format!("{option} takes a whole number, not {value:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<Arguments, String> {
        Arguments::parse(text.split_whitespace().map(str::to_owned))
    }

    #[test]
    fn reads_paths_and_options_in_any_order() {
        let arguments =
            parse("--columns 40 in.png --preview p.png out.json --brighten 0.5")
                .unwrap();
        assert_eq!(arguments.brighten, Some(0.5));
        assert_eq!(parse("a b --glow 2").unwrap().glow, Some(2.0));
        let matching = parse("a b --match shape").unwrap().matching;
        assert_eq!(matching, Some(Matching::Shape));
        assert_eq!(parse("a b --detail 500").unwrap().detail, Some(500));
        assert_eq!(parse("a b --edges 200").unwrap().edges, Some(200));
        assert_eq!(arguments.input, PathBuf::from("in.png"));
        assert_eq!(arguments.output, PathBuf::from("out.json"));
        assert_eq!(arguments.columns, Some(40));
        assert_eq!(arguments.preview, Some(PathBuf::from("p.png")));
        assert_eq!(arguments.characters, None);
    }

    #[test]
    fn rejects_bad_input() {
        for text in [
            "in.png",
            "in.png out.json extra",
            "in.png out.json --columns 0",
            "in.png out.json --columns",
            "in.png out.json --colour red",
            "in.png out.json --brighten 2",
            "in.png out.json --glow -1",
            "in.png out.json --match edges",
            "in.png out.json --detail lots",
            "in.png out.json --edges -1",
        ] {
            assert!(parse(text).is_err(), "{text}");
        }
    }
}
