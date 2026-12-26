//! Which route a path belongs to: the tree of gin, written as a comparison with every pattern.

use crate::gocompat::gostring::decode_utf8;

/// What the router found out about a request. It is in the extensions of the request.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MatchedRoute {
    /// `c.FullPath()`, such as `/api/board/:bid`. It is empty for a request that no route matches.
    pub full_path: String,
    /// `c.Params`. The value of `*name` begins with a slash.
    pub params: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Segment {
    Text(String),
    Param(String),
    CatchAll(String),
}

/// The path of a route, such as `/board/:bid` or `/static/*filepath`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    full_path: String,
    segments: Vec<Segment>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Found {
    /// The index of the pattern.
    Route(usize),
    /// Another path is asked for: the same one with a slash at its end, or without it.
    Redirect,
    Nothing,
}

impl Pattern {
    pub fn new(full_path: &str) -> Self {
        let segments = full_path.strip_prefix('/').unwrap_or(full_path).split('/');
        let segments = segments.map(|segment| match segment.split_at_checked(1) {
            Some((":", name)) => Segment::Param(name.to_string()),
            Some(("*", name)) => Segment::CatchAll(name.to_string()),
            _ => Segment::Text(segment.to_string()),
        });
        Pattern {
            full_path: full_path.to_string(),
            segments: segments.collect(),
        }
    }

    pub fn full_path(&self) -> &str {
        &self.full_path
    }

    fn matches(&self, path: &[&[u8]]) -> bool {
        let ends_with_catch_all = matches!(self.segments.last(), Some(Segment::CatchAll(_)));
        let has_length = if ends_with_catch_all {
            path.len() >= self.segments.len()
        } else {
            path.len() == self.segments.len()
        };
        has_length && self.starts_like(path)
    }

    /// Only a param in the middle of a path can be empty.
    fn has_empty_end(&self, path: &[&[u8]]) -> bool {
        matches!(self.segments.last(), Some(Segment::Param(_)))
            && path.last().is_some_and(|last| last.is_empty())
    }

    /// Whether the segments that both have match.
    fn starts_like(&self, path: &[&[u8]]) -> bool {
        self.segments.iter().zip(path).all(
            |(segment, value)| !matches!(segment, Segment::Text(text) if text.as_bytes() != *value),
        )
    }

    /// Of two patterns that match, gin takes the one that has a text at the first segment where they
    /// differ, and a param rather than the rest of the path.
    fn preference(&self) -> impl Iterator<Item = u8> {
        self.segments.iter().map(|segment| match segment {
            Segment::Text(_) => 0,
            Segment::Param(_) => 1,
            Segment::CatchAll(_) => 2,
        })
    }

    fn params(&self, path: &[&[u8]]) -> Vec<(String, String)> {
        let values = self.segments.iter().enumerate();
        let values = values.filter_map(|(i, segment)| match segment {
            Segment::Text(_) => None,
            Segment::Param(name) => Some((name.clone(), decode_utf8(path[i]))),
            Segment::CatchAll(name) => {
                let rest = path[i..].join(&b'/');
                Some((name.clone(), format!("/{}", decode_utf8(&rest))))
            }
        });
        values.collect()
    }

    /// Whether the pattern goes on with a slash after these segments, and the tree of gin has a node
    /// that begins with this slash.
    fn branches_after(&self, path: &[&[u8]], all: &[Pattern]) -> bool {
        let length = path.len();
        if self.segments.len() <= length || !self.starts_like(path) {
            return false;
        }
        match &self.segments[length - 1] {
            Segment::Param(_) => true,
            Segment::CatchAll(_) => false,
            Segment::Text(text) => all.iter().any(|other| {
                other.segments.len() >= length
                    && other.segments[..length - 1] == self.segments[..length - 1]
                    && matches!(&other.segments[length - 1], Segment::Text(longer)
                        if longer.starts_with(text.as_str())
                            && (longer != text || other.segments.len() == length))
            }),
        }
    }

    /// The route of this pattern for a path that it matches.
    pub fn route(&self, path: &[u8]) -> MatchedRoute {
        let path = split(path).unwrap_or_default();
        MatchedRoute {
            full_path: self.full_path.clone(),
            params: self.params(&path),
        }
    }
}

/// `None` for something that is not a path, such as the `*` of an OPTIONS request.
fn split(path: &[u8]) -> Option<Vec<&[u8]>> {
    let path = path.strip_prefix(b"/")?;
    Some(path.split(|c| *c == b'/').collect())
}

/// `node.getValue`. The path is the unescaped one.
pub fn find(patterns: &[Pattern], path: &[u8]) -> Found {
    let Some(segments) = split(path) else {
        return Found::Nothing;
    };
    if let Some(index) = best_match(patterns, &segments) {
        return Found::Route(index);
    }
    if path == b"/" {
        return Found::Nothing;
    }
    let is_redirected = match &segments[..] {
        [before @ .., []] => {
            let mut patterns_before = patterns.iter();
            patterns_before.any(|p| p.matches(before) || p.branches_after(before, patterns))
        }
        _ => {
            let with_slash = [&segments[..], &[b""]].concat();
            best_match(patterns, &with_slash).is_some_and(|index| {
                let pattern = &patterns[index].segments;
                pattern.len() == with_slash.len()
            })
        }
    };
    if is_redirected {
        Found::Redirect
    } else {
        Found::Nothing
    }
}

fn best_match(patterns: &[Pattern], path: &[&[u8]]) -> Option<usize> {
    let matching = patterns
        .iter()
        .enumerate()
        .filter(|(_, p)| p.matches(path) && !p.has_empty_end(path));
    let best = matching.min_by(|(_, a), (_, b)| a.preference().cmp(b.preference()));
    best.map(|(index, _)| index)
}
