//! Files and their text: linked documents' sources kept byte for byte,
//! merging, and Markdown made for files that aren't Markdown. The readers
//! are `content::md` and `content::html`.

pub mod convert;
pub mod merge;
pub mod source;
