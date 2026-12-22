//! Lightweight, 100% local, zero-download vector representations for hybrid search.
//!
//! Uses deterministic signed feature hashing over normalized words, simple stems,
//! word bigrams, and character 3-grams into a compact 256-dim L2-normalized vector.
//! This adds fuzzy/morphological semantic recall with <1 KB per memory and zero external models.

pub const EMBEDDING_DIM: usize = 256;

const STOPWORDS: &[&str] = &[
    "a", "an", "and", "are", "as", "at", "be", "been", "being", "but", "by", "can", "could",
    "did", "do", "does", "for", "from", "had", "has", "have", "he", "her", "hers", "him", "his",
    "how", "i", "if", "in", "into", "is", "it", "its", "just", "me", "my", "of", "on", "or",
    "our", "ours", "she", "should", "so", "some", "that", "the", "their", "them", "there", "these",
    "they", "this", "those", "to", "us", "was", "we", "were", "what", "when", "where", "which",
    "who", "why", "will", "with", "would", "you", "your", "yours", "about", "tell", "know",
    "remember", "please",
];

pub fn is_stopword(word: &str) -> bool {
    STOPWORDS.binary_search(&word).is_ok() || STOPWORDS.contains(&word)
}

pub fn tokenize(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for raw_ch in text.chars() {
        let ch = match raw_ch {
            '\u{2019}' | '\u{2018}' | '\u{02bc}' => '\'',
            other => other,
        };
        if ch.is_alphanumeric() || ch == '\'' {
            for lc in ch.to_lowercase() {
                cur.push(lc);
            }
        } else if !cur.is_empty() {
            let trimmed = cur.trim_matches('\'').to_string();
            if !trimmed.is_empty() {
                out.push(trimmed);
            }
            cur.clear();
        }
    }
    if !cur.is_empty() {
        let trimmed = cur.trim_matches('\'').to_string();
        if !trimmed.is_empty() {
            out.push(trimmed);
        }
    }
    out
}

pub fn simple_stem(word: &str) -> String {
    match word {
        "fed" | "feeds" | "feeding" => return "feed".to_string(),
        "written" | "writes" | "writing" | "wrote" => return "write".to_string(),
        "kept" | "keeps" | "keeping" => return "keep".to_string(),
        "taught" | "teaches" | "teaching" | "teacher" => return "teach".to_string(),
        "studies" | "studying" | "studied" => return "teach".to_string(),
        "drove" | "driven" | "drives" | "driving" => return "drive".to_string(),
        _ => {}
    }
    let mut w = word.to_string();
    if w.len() > 5 && w.ends_with("ing") {
        w.truncate(w.len() - 3);
    } else if w.len() > 4 && w.ends_with("ies") {
        w.truncate(w.len() - 3);
        w.push('y');
    } else if w.len() > 4 && w.ends_with("es") && !w.ends_with("ses") {
        w.truncate(w.len() - 2);
    } else if w.len() > 4 && w.ends_with("ed") {
        w.truncate(w.len() - 2);
    } else if w.len() > 3 && w.ends_with('s') && !w.ends_with("ss") {
        w.truncate(w.len() - 1);
    }
    w
}

pub fn content_tokens(text: &str) -> Vec<String> {
    tokenize(text)
        .into_iter()
        .filter(|w| w.len() > 1 && !is_stopword(w))
        .collect()
}

/// Content words for matching questions against memories. Unlike `content_tokens` (which
/// stays fixed because stored embeddings are built from it), this folds curly apostrophes,
/// possessives and common contractions to their base word, so "mom's" matches "mom" and
/// "what's" / "i'm" are treated as the stopwords they are.
pub fn content_terms(text: &str) -> Vec<String> {
    let folded = text.replace(['\u{2019}', '\u{2018}'], "'");
    tokenize(&folded)
        .into_iter()
        .map(|w| match w.split_once('\'') {
            Some((base, "s" | "m" | "re" | "ve" | "ll" | "d")) => base.to_string(),
            _ => w,
        })
        .filter(|w| w.len() > 1 && !is_stopword(w))
        .collect()
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn add_feature(vec: &mut [f32; EMBEDDING_DIM], feature: &str, weight: f32) {
    let h = fnv1a_64(feature.as_bytes());
    let idx = (h as usize) % EMBEDDING_DIM;
    let sign = if (h >> 63) == 0 { 1.0 } else { -1.0 };
    vec[idx] += sign * weight;
}

pub fn compute_embedding(text: &str) -> Vec<f32> {
    let mut vec = [0.0f32; EMBEDDING_DIM];
    let tokens = content_tokens(text);

    for (i, token) in tokens.iter().enumerate() {
        let stem = simple_stem(token);
        add_feature(&mut vec, &format!("w:{token}"), 1.8);
        if stem != *token {
            add_feature(&mut vec, &format!("s:{stem}"), 1.5);
        }

        // Character 3-grams for typo tolerance & morphological similarity
        let padded = format!("^{stem}$");
        let chars: Vec<char> = padded.chars().collect();
        if chars.len() >= 3 {
            for win in chars.windows(3) {
                let tri: String = win.iter().collect();
                add_feature(&mut vec, &format!("c:{tri}"), 0.55);
            }
        }

        // Adjacent content-word bigram for phrase cohesion
        if i + 1 < tokens.len() {
            let next_stem = simple_stem(&tokens[i + 1]);
            add_feature(&mut vec, &format!("b:{stem}_{next_stem}"), 1.2);
        }
    }

    let norm = vec.iter().map(|v| v * v).sum::<f32>().sqrt();
    if norm > 0.0 {
        for v in &mut vec {
            *v /= norm;
        }
    }
    vec.to_vec()
}

pub fn encode_embedding(vec: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(vec.len() * 4);
    for &v in vec {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

pub fn decode_embedding(bytes: &[u8]) -> Vec<f32> {
    bytes
        .chunks_exact(4)
        .map(|chunk| f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
        .collect()
}

pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    a.iter().zip(b.iter()).map(|(x, y)| x * y).sum::<f32>().clamp(-1.0, 1.0)
}

/// Decodes a little-endian `f32` embedding BLOB directly into a stack/inline `[f32; EMBEDDING_DIM]`
/// array without heap allocation.
pub fn decode_embedding_fixed(bytes: &[u8]) -> Option<[f32; EMBEDDING_DIM]> {
    if bytes.len() != EMBEDDING_DIM * 4 {
        return None;
    }
    let mut out = [0.0f32; EMBEDDING_DIM];
    for (dst, chunk) in out.iter_mut().zip(bytes.chunks_exact(4)) {
        *dst = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
    }
    Some(out)
}

/// 4-way unrolled dot product over aligned `[f32; EMBEDDING_DIM]` slices so LLVM emits
/// vectorized SIMD (`mulps`/`vfmadd`) instructions across 50,000+ vectors.
#[inline]
pub fn cosine_similarity_fixed(
    query: &[f32; EMBEDDING_DIM],
    mem: &[f32; EMBEDDING_DIM],
) -> f32 {
    let mut s0 = 0.0f32;
    let mut s1 = 0.0f32;
    let mut s2 = 0.0f32;
    let mut s3 = 0.0f32;
    let mut i = 0usize;
    while i < EMBEDDING_DIM {
        s0 += query[i] * mem[i];
        s1 += query[i + 1] * mem[i + 1];
        s2 += query[i + 2] * mem[i + 2];
        s3 += query[i + 3] * mem[i + 3];
        i += 4;
    }
    ((s0 + s1) + (s2 + s3)).clamp(-1.0, 1.0)
}

/// Computes cosine similarity directly against a serialized little-endian `f32` embedding BLOB
/// without allocating a temporary `Vec<f32>`.
pub fn cosine_similarity_bytes(query_vec: &[f32], bytes: &[u8]) -> f32 {
    if query_vec.is_empty() || bytes.len() != query_vec.len() * 4 {
        return 0.0;
    }
    let mut s0 = 0.0f32;
    let mut s1 = 0.0f32;
    let mut s2 = 0.0f32;
    let mut s3 = 0.0f32;
    let mut q_chunks = query_vec.chunks_exact(4);
    let mut b_chunks = bytes.chunks_exact(16);
    for (q, b) in (&mut q_chunks).zip(&mut b_chunks) {
        s0 += q[0] * f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        s1 += q[1] * f32::from_le_bytes([b[4], b[5], b[6], b[7]]);
        s2 += q[2] * f32::from_le_bytes([b[8], b[9], b[10], b[11]]);
        s3 += q[3] * f32::from_le_bytes([b[12], b[13], b[14], b[15]]);
    }
    let mut sum = (s0 + s1) + (s2 + s3);
    for (q, chunk) in q_chunks.remainder().iter().zip(b_chunks.remainder().chunks_exact(4)) {
        sum += *q * f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
    }
    sum.clamp(-1.0, 1.0)
}

#[inline]
pub fn word_count(text: &str) -> usize {
    if text.is_ascii() {
        let mut count = 0usize;
        let mut in_word = false;
        for &b in text.as_bytes() {
            let is_ws = b.is_ascii_whitespace();
            if !is_ws && !in_word {
                count += 1;
                in_word = true;
            } else if is_ws {
                in_word = false;
            }
        }
        count
    } else {
        text.split_whitespace().count()
    }
}
