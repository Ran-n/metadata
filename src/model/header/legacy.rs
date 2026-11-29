/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 14:05:29.078035
+ Revised: 	2026/11/29 14:30:02.227977
*/

//! A type whose headers changed shape: an older header (as metadatos wrote it) is still read, and the first update
//! rewrites it in the current shape, keeping its Authors and Created; new headers take the current shape.

use super::{AUTHORS, CREATED, Fields, Format, REVISED};
use crate::model::text::Text;

pub(super) struct Legacy {
    pub(super) current: Box<dyn Format>,
    pub(super) older: Box<dyn Format>,
}

impl Legacy {
    fn has_older_only(&self, text: &Text) -> bool {
        self.current.view(text).is_empty() && !self.older.view(text).is_empty()
    }

    /// The format of the header the file has: the current one unless only an older header is there.
    fn in_use(&self, text: &Text) -> &dyn Format {
        if self.has_older_only(text) { self.older.as_ref() } else { self.current.as_ref() }
    }

    /// Rewrites an older header in the current shape with its Authors and Created (its Revised when it has no
    /// Created, else `stamp`), before an update; a current header or none is left as it is.
    fn upgrade(&self, text: &mut Text, stamp: &str) {
        if !self.has_older_only(text) {
            return;
        }
        let author = self.older.value(text, AUTHORS).unwrap_or_default();
        let created = self.older.value(text, CREATED).or_else(|| self.older.value(text, REVISED));
        self.older.delete(text);
        self.current.create(text, &Fields { author: &author, stamp: created.as_deref().unwrap_or(stamp) });
    }
}

impl Format for Legacy {
    fn view(&self, text: &Text) -> Vec<String> {
        self.in_use(text).view(text)
    }

    fn value(&self, text: &Text, label: &str) -> Option<String> {
        self.in_use(text).value(text, label)
    }

    fn create(&self, text: &mut Text, fields: &Fields<'_>) -> bool {
        self.in_use(text).create(text, fields)
    }

    fn touch(&self, text: &mut Text, stamp: &str) -> bool {
        if self.in_use(text).value(text, REVISED).is_none() {
            return false;
        }
        self.upgrade(text, stamp);
        self.current.touch(text, stamp)
    }

    fn delete(&self, text: &mut Text) -> bool {
        self.in_use(text).delete(text)
    }

    fn add_author(&self, text: &mut Text, author: &str) -> bool {
        self.upgrade(text, "");
        self.current.add_author(text, author)
    }
}
