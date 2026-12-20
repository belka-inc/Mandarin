use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct MeasurementKey {
    text: String,
    size: u32,
    font_key: u32,
    bold: bool,
    italic: bool,
}

pub struct MeasurementCache {
    entries: HashMap<MeasurementKey, f32>,
    limit: usize,
    hits: u64,
    misses: u64,
}

impl MeasurementCache {
    pub fn new(limit: usize) -> Self {
        Self {
            entries: HashMap::with_capacity(1024),
            limit,
            hits: 0,
            misses: 0,
        }
    }

    pub fn measure<F>(
        &mut self,
        text: &str,
        size: f32,
        font_key: u32,
        bold: bool,
        italic: bool,
        calculate: F,
    ) -> f32
    where
        F: FnOnce() -> f32,
    {
        if text.len() > 256 {
            return calculate();
        }

        let key = MeasurementKey {
            text: text.to_owned(),
            size: size.to_bits(),
            font_key,
            bold,
            italic,
        };

        if let Some(&width) = self.entries.get(&key) {
            self.hits += 1;
            return width;
        }

        self.misses += 1;

        let width = calculate();

        if self.entries.len() >= self.limit {
            self.entries.clear();
        }

        if width.is_finite() && width >= 0.0 {
            self.entries.insert(key, width);
        }

        width
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn hits(&self) -> u64 {
        self.hits
    }

    pub fn misses(&self) -> u64 {
        self.misses
    }

    pub fn hit_rate(&self) -> f64 {
        let total = self.hits + self.misses;

        if total == 0 {
            return 0.0;
        }

        self.hits as f64 / total as f64 * 100.0
    }
}

impl Default for MeasurementCache {
    fn default() -> Self {
        Self::new(8192)
    }
}
