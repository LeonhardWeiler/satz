use super::*;
use loro::{Frontiers, ID, IdSpan, event::DiffBatch};

const RESTORED: &str = "restore";

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    pub peer: String,
    pub counter: i32,
    pub time: f64,
    pub restored: bool,
    pub edits: u32,
    pub page: Option<String>,
}

pub(super) struct Replay {
    doc: LoroDoc,
    nodes: Arc<Mutex<HashSet<TreeID>>>,
    _sub: Subscription,
    roots: HashMap<ID, (usize, HashSet<TreeID>)>,
}

impl Replay {
    #[expect(
        clippy::disallowed_methods,
        reason = "replays this document's own changes into a scratch doc"
    )]
    fn new(from: &LoroDoc) -> Replay {
        let doc = LoroDoc::new();
        let start = from.shallow_since_frontiers();
        if let Some(Ok(bytes)) =
            (!start.is_empty()).then(|| from.export(ExportMode::state_only(Some(&start))))
        {
            _ = doc.import(&bytes);
        }
        let nodes = Arc::new(Mutex::new(HashSet::new()));
        let n = nodes.clone();
        let sub = doc.subscribe_root(Arc::new(move |e| {
            let mut n = n.lock().unwrap();
            for d in &e.events {
                touched(d, &mut n);
            }
        }));
        Replay { doc, nodes, _sub: sub, roots: HashMap::new() }
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "replays this document's own changes into a scratch doc"
    )]
    fn roots(&mut self, from: &LoroDoc, id: ID, len: usize) -> HashSet<TreeID> {
        let (done, mut roots) = self.roots.remove(&id).unwrap_or_default();
        if done < len {
            let span = IdSpan::new(id.peer, id.counter + done as i32, id.counter + len as i32);
            if let Ok(bytes) = from.export(ExportMode::updates_in_range(vec![span])) {
                _ = self.doc.import(&bytes);
            }
            let tree = self.doc.get_tree("nodes");
            roots.extend(self.nodes.lock().unwrap().drain().map(|mut r| {
                while let Some(TreeParentId::Node(p)) = tree.parent(r) {
                    r = p;
                }
                r
            }));
        }
        self.roots.insert(id, (len, roots.clone()));
        roots
    }
}

impl Doc {
    pub fn versions(&self) -> Vec<Version> {
        let since = self.doc.shallow_since_vv();
        let mut changes = Vec::new();
        for (&peer, &end) in self.doc.oplog_vv().iter() {
            let mut c = since.get(&peer).copied().unwrap_or(0);
            while c < end {
                let Some(m) = self.doc.get_change(ID::new(peer, c)) else {
                    break;
                };
                c = m.id.counter + m.len as i32;
                changes.push(m);
            }
        }
        changes.sort_by_key(|m| m.lamport);
        let sheets: Vec<TreeID> = (self.tree.roots().into_iter())
            .filter(|&r| matches!(self.kind(r), Some(NodeKind::Page | NodeKind::Master)))
            .collect();
        let mut replay = self.replay.borrow_mut();
        let replay = replay.get_or_insert_with(|| Replay::new(&self.doc));
        let mut out: Vec<Version> = (changes.into_iter())
            .map(|m| {
                let roots = replay.roots(&self.doc, m.id, m.len);
                Version {
                    peer: m.id.peer.to_string(),
                    counter: m.id.counter + m.len as i32 - 1,
                    time: m.timestamp as f64,
                    restored: m.message.as_deref() == Some(RESTORED),
                    edits: m.len as u32,
                    page: (sheets.iter().find(|s| roots.contains(s)))
                        .map(std::string::ToString::to_string),
                }
            })
            .collect();
        out.reverse();
        out
    }

    fn at(&self, peer: &str, counter: i32) -> Res<Frontiers> {
        let id = ID::new(peer.parse().map_err(err)?, counter);
        if !self.doc.oplog_vv().includes_id(id)
            || self.doc.shallow_since_vv().get(&id.peer).is_some_and(|&s| id.counter < s)
        {
            return Err(Error::NoVersion);
        }
        Ok(Frontiers::from(id))
    }

    pub fn preview(&mut self, version: Option<(&str, i32)>) -> Res<()> {
        match version {
            Some((peer, counter)) => {
                let at = self.at(peer, counter)?;
                self.undo.pause();
                self.doc.checkout(&at)?;
            }
            None if self.doc.is_detached() => {
                self.doc.try_checkout_to_latest()?;
                self.undo.resume();
            }
            None => return Ok(()),
        }
        self.changed.lock().unwrap().take();
        self.purge();
        self.prevs.take();
        self.invalidate();
        self.retain_images()
    }

    pub(super) fn restore(&self, peer: &str, counter: i32) -> Res<Vec<String>> {
        let to = self.at(peer, counter)?;
        let mut gone = HashSet::new();
        let mut diff = DiffBatch::default();
        diff.set_full_state(true);
        for (id, d) in self.doc.diff(&self.doc.state_frontiers(), &to)?.iter() {
            let mut d = d.clone();
            if let Diff::Tree(tree) = &mut d {
                tree.to_mut().diff.retain(|i| {
                    let goes = matches!(i.action, TreeExternalDiff::Delete { .. });
                    goes.then(|| gone.insert(i.target)).is_none()
                });
            }
            let _ = diff.push(id.clone(), d);
        }
        self.doc.apply_diff(diff)?;
        let trash = self.trash()?;
        for &n in &gone {
            let parent = self.tree.parent(n).and_then(parent_node);
            if n != trash && parent.is_none_or(|p| p != trash && !gone.contains(&p)) {
                self.tree.mov(n, trash)?;
            }
        }
        self.retain_images()?;
        self.message.set(Some(RESTORED));
        Ok(vec![])
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;

    #[test]
    fn versions_replay_only_new_changes_and_match_a_fresh_replay() {
        let (mut d, p) = empty();
        create(&mut d, &p, NewKind::Rect, [0.0, 0.0, 10.0, 10.0]);
        let first = d.versions();
        create(&mut d, &p, NewKind::Ellipse, [0.0, 0.0, 10.0, 10.0]);
        d.doc.set_next_commit_message("apart");
        create(&mut d, &p, NewKind::Rect, [20.0, 0.0, 10.0, 10.0]);
        let cached = d.versions();
        d.replay.take();
        assert_eq!(cached, d.versions());
        assert!(cached.len() >= first.len());
        assert!(cached.iter().all(|v| v.page.as_deref() == Some(p.as_str())));
    }

    #[test]
    fn a_version_is_restored_in_a_change_that_undo_takes_back_and_a_saved_document_drops_them() {
        let (mut d, p) = empty();
        create(&mut d, &p, NewKind::Rect, [0.0, 0.0, 10.0, 10.0]);
        let one = d.versions()[0].clone();
        d.doc.set_next_commit_message("apart");
        create(&mut d, &p, NewKind::Ellipse, [0.0, 0.0, 10.0, 10.0]);
        let both = page(&d);
        assert_eq!(both.children.len(), 2);
        let saved = Doc::load(&d.save()).unwrap();
        assert!(!saved.versions().contains(&one));
        assert_eq!(page(&saved).children.len(), 2);
        let restore = |peer: &str, counter| Command::Restore { peer: peer.into(), counter };
        assert_eq!(d.apply(restore(&one.peer, one.counter + 1000)).err(), Some(Error::NoVersion));
        assert_eq!(d.apply(restore("1", 0)).err(), Some(Error::NoVersion));
        let n = d.versions().len();
        d.apply(restore(&one.peer, one.counter)).unwrap();
        assert_eq!(page(&d).children.len(), 1);
        let v = d.versions();
        assert!(v.len() > n && v[0].restored && v[0].time > 0.0);
        create(&mut d, &p, NewKind::Table, [0.0, 0.0, 90.0, 60.0]);
        d.apply(Command::Undo).unwrap();
        d.apply(Command::Undo).unwrap();
        assert_eq!(page(&d), both);
    }

    #[test]
    fn a_version_names_its_page_and_is_previewed_without_touching_the_document_or_undo() {
        let (mut d, p) = empty();
        create(&mut d, &p, NewKind::Rect, [0.0, 0.0, 10.0, 10.0]);
        let one = d.versions()[0].clone();
        assert_eq!(one.page.as_deref(), Some(p.as_str()));
        d.doc.set_next_commit_message("apart");
        create(&mut d, &p, NewKind::Ellipse, [0.0, 0.0, 10.0, 10.0]);
        let (version, n) = (d.version(), d.versions().len());
        assert_eq!(d.preview(Some((&one.peer, one.counter + 1000))).err(), Some(Error::NoVersion));
        d.preview(Some((&one.peer, one.counter))).unwrap();
        assert_eq!(page(&d).children.len(), 1);
        assert_eq!(d.apply(Command::Undo).err(), Some(Error::Previewing));
        d.preview(None).unwrap();
        assert_eq!(page(&d).children.len(), 2);
        assert_eq!((d.version(), d.versions().len()), (version, n));
        d.apply(Command::Undo).unwrap();
        assert_eq!(page(&d).children.len(), 1);
        let mut saved = Doc::load(&d.save()).unwrap();
        let ids = vec![page(&saved).children[0].id.clone()];
        saved.apply(Command::Delete { ids }).unwrap();
        assert_eq!(saved.versions()[0].page.as_deref(), Some(p.as_str()));
    }

    #[test]
    fn undoing_a_restore_brings_the_image_back_with_its_layer() {
        let (mut d, p) = empty();
        create(&mut d, &p, NewKind::Rect, [0.0, 0.0, 10.0, 10.0]);
        let Version { peer, counter, .. } = d.versions()[0].clone();
        let hash = d.add_image(&image::tests::png(31, 20), None).unwrap().hash;
        d.apply(Command::Restore { peer, counter }).unwrap();
        d.apply(Command::Undo).unwrap();
        assert!(image::info(&hash).is_some());
    }

    #[test]
    fn previewing_a_version_before_a_linked_image_keeps_the_image_read() {
        let (mut d, p) = empty();
        create(&mut d, &p, NewKind::Rect, [0.0, 0.0, 10.0, 10.0]);
        let one = d.versions()[0].clone();
        let png = image::tests::png(30, 20);
        let hash = d.add_image(&png, Some("a.png".into())).unwrap().hash;
        d.preview(Some((&one.peer, one.counter))).unwrap();
        d.preview(None).unwrap();
        assert!(image::info(&hash).is_some());
    }
}
