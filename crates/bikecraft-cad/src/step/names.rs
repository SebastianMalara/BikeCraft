use super::Result;
use std::fmt::Write;

/// Add the STEP representation item names that cadrum 0.9.3 leaves empty.
/// Match complete instance starts in its Part 21 DATA section and require one
/// B-rep per selected body. The flat writer emits these instances in input order.
pub(super) fn name_solids<'a>(
    step: &str,
    names: impl IntoIterator<Item = &'a str>,
) -> Result<String> {
    let mut names = names.into_iter();
    let mut output = String::with_capacity(step.len());
    let mut data_section = false;
    for line in step.split_inclusive('\n') {
        match line.trim() {
            "DATA;" => data_section = true,
            "ENDSEC;" => data_section = false,
            _ => {}
        }
        if data_section {
            if let Some(offset) = empty_solid_name(line) {
                let name = names
                    .next()
                    .ok_or("STEP writer emitted more solid names than input bodies")?;
                output.push_str(&line[..offset]);
                escape(name, &mut output);
                output.push_str(&line[offset..]);
                continue;
            }
        }
        output.push_str(line);
    }
    if names.next().is_some() {
        return Err("STEP writer emitted fewer unnamed solid entities than input bodies".into());
    }
    Ok(output)
}

fn empty_solid_name(line: &str) -> Option<usize> {
    let (id, value) = line.split_once('=')?;
    let id = id.trim().strip_prefix('#')?;
    if id.is_empty() || !id.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let value = value
        .trim_start()
        .strip_prefix("MANIFOLD_SOLID_BREP")?
        .trim_start();
    let args = value.strip_prefix('(')?.trim_start();
    let second_quote = args.strip_prefix("''")?.trim_start();
    second_quote
        .starts_with(',')
        .then_some(line.len() - args.len() + 1)
}

fn escape(name: &str, output: &mut String) {
    for ch in name.chars() {
        match ch {
            '\'' => output.push_str("''"),
            '\\' => output.push_str("\\\\"),
            ' '..='~' => output.push(ch),
            ch if ch as u32 <= 0xffff => {
                write!(output, "\\X2\\{:04X}\\X0\\", ch as u32).expect("writing to a String")
            }
            ch => write!(output, "\\X4\\{:08X}\\X0\\", ch as u32).expect("writing to a String"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_only_solid_entities_and_escapes_part_21_strings() {
        let step = "HEADER;\n#1 = MANIFOLD_SOLID_BREP('',#2);\nENDSEC;\nDATA;\n#1 = MANIFOLD_SOLID_BREP('',#2);\nENDSEC;\n";
        let named = name_solids(step, ["Tige d'été \\ 🚲"]).unwrap();
        assert_eq!(named.matches("MANIFOLD_SOLID_BREP('',").count(), 1);
        assert!(named.contains(r"'Tige d''\X2\00E9\X0\t\X2\00E9\X0\ \\ \X4\0001F6B2\X0\'"));
        assert!(name_solids(step, ["one", "two"]).is_err());
        assert!(name_solids(step, []).is_err());
    }
}
