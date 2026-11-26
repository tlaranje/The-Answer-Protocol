use crate::gui::state::App;

pub fn format_name(raw: &str) -> String {
    raw.split(|c: char| c == '_' || c.is_whitespace())
        .filter(|w| !w.is_empty())
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => {
                    first.to_uppercase().collect::<String>() + &chars.as_str().to_lowercase()
                }
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

impl App {
    pub fn capitalize(&mut self, s: &str) -> String {
        let mut chars = s.chars();
        match chars.next() {
            Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
            None => String::new(),
        }
    }

    pub fn format_id_part(&mut self, id: &str, part_index: usize) -> String {
        let clean = if part_index == 0 {
            id.split('.').next().unwrap_or(id)
        } else {
            id.split('.').nth(part_index).unwrap_or(id)
        };
        self.capitalize(clean)
    }
}
