use std::collections::HashMap;
use std::fs;
use std::path::Path;

pub const CLIP_CONTEXT_LEN: usize = 77;
pub const CLIP_SOT_TOKEN: i64 = 49406;
pub const CLIP_EOT_TOKEN: i64 = 49407;

/// Pure-Rust CLIP BPE Tokenizer matching clip_vocab.json + clip_merges.txt.
pub struct ClipBPETokenizer {
    encoder: HashMap<String, i64>,
    bpe_ranks: HashMap<(String, String), usize>,
}

impl ClipBPETokenizer {
    pub fn from_files(vocab_path: &Path, merges_path: &Path) -> Result<Self, String> {
        let vocab_raw = fs::read_to_string(vocab_path).map_err(|e| e.to_string())?;
        let encoder: HashMap<String, i64> = serde_json::from_str(&vocab_raw).map_err(|e| e.to_string())?;
        let merges_raw = fs::read_to_string(merges_path).map_err(|e| e.to_string())?;
        let mut bpe_ranks = HashMap::new();
        for (rank, line) in merges_raw.lines().skip(1).take(48894).enumerate() {
            let mut parts = line.split_whitespace();
            if let (Some(a), Some(b)) = (parts.next(), parts.next()) {
                bpe_ranks.insert((a.to_string(), b.to_string()), rank);
            }
        }
        Ok(Self { encoder, bpe_ranks })
    }

    pub fn from_maps(encoder: HashMap<String, i64>, merges: Vec<(String, String)>) -> Self {
        let bpe_ranks = merges.into_iter().enumerate().map(|(i, p)| (p, i)).collect();
        Self { encoder, bpe_ranks }
    }

    fn bpe(&self, token: &str) -> Vec<String> {
        let chars: Vec<char> = token.chars().collect();
        if chars.is_empty() {
            return Vec::new();
        }
        let mut word: Vec<String> = chars[..chars.len() - 1].iter().map(|c| c.to_string()).collect();
        word.push(format!("{}</w>", chars[chars.len() - 1]));

        loop {
            if word.len() < 2 {
                break;
            }
            let mut best_pair: Option<(usize, String, String)> = None;
            for i in 0..(word.len() - 1) {
                let pair = (word[i].clone(), word[i + 1].clone());
                if let Some(&rank) = self.bpe_ranks.get(&pair) {
                    if best_pair.as_ref().map(|b| rank < b.0).unwrap_or(true) {
                        best_pair = Some((rank, pair.0, pair.1));
                    }
                }
            }
            let Some((_, first, second)) = best_pair else { break };
            let mut merged = Vec::with_capacity(word.len());
            let mut i = 0;
            while i < word.len() {
                if i + 1 < word.len() && word[i] == first && word[i + 1] == second {
                    merged.push(format!("{first}{second}"));
                    i += 2;
                } else {
                    merged.push(word[i].clone());
                    i += 1;
                }
            }
            word = merged;
        }
        word
    }

    pub fn encode(&self, text: &str) -> [i64; CLIP_CONTEXT_LEN] {
        let mut out = [0i64; CLIP_CONTEXT_LEN];
        out[0] = CLIP_SOT_TOKEN;
        let mut pos = 1usize;

        for raw_word in text.to_ascii_lowercase().split_whitespace() {
            let clean: String = raw_word.chars().filter(|c| c.is_alphanumeric() || *c == '\'' || *c == '-').collect();
            if clean.is_empty() {
                continue;
            }
            for piece in self.bpe(&clean) {
                if pos >= CLIP_CONTEXT_LEN - 1 {
                    break;
                }
                if let Some(&id) = self.encoder.get(&piece) {
                    out[pos] = id;
                    pos += 1;
                }
            }
            if pos >= CLIP_CONTEXT_LEN - 1 {
                break;
            }
        }
        out[pos.min(CLIP_CONTEXT_LEN - 1)] = CLIP_EOT_TOKEN;
        out
    }
}