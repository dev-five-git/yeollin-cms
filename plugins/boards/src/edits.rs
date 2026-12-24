//! Changes to a post that visitors see, or soon will.
//!
//! Where somebody has to approve posts, they are kept apart until then. Visitors get all
//! of them at once.

use sea_orm::{
    ActiveModelTrait, ConnectionTrait, DatabaseTransaction, EntityTrait, IntoActiveModel,
};
use serde_json::json;
use site::Clock;
use yeollin_plugin::{
    yeollin_core::{
        copy_entry, drop_copy, find_copies, take_over_copy, ContentCopy, ContentEdit,
        ContentSnapshot,
    },
    ContentRecord, ContentRepository, PluginError, PluginResult, Trash,
};

use crate::{
    attachments::{self, assign, of_post},
    models::{attachments as files, boards, post_edits, posts},
    names::unreadable,
    options::Options,
    post::{Post, PostFields, COLLECTION},
    visibility::{PostClock, PostStatus},
};

pub(crate) struct Edit {
    pub own: post_edits::Model,
    /// The texts.
    pub copy: ContentCopy,
    /// Files that visitors do not have yet.
    pub added: Vec<files::Model>,
}

impl Edit {
    pub async fn load(db: &impl ConnectionTrait, entry: &str) -> PluginResult<Option<Self>> {
        let Some(own) = post_edits::Entity::find_by_id(entry).one(db).await? else {
            return Ok(None);
        };
        let mut copies = find_copies(db, COLLECTION, &[entry.to_string()]).await?;
        let copy = copies.pop().ok_or_else(|| {
            tracing::error!(%entry, "The changes to a post have no texts");
            PluginError::internal()
        })?;
        let added = of_post(db, &copy.id).await?;
        Ok(Some(Self { own, copy, added }))
    }

    /// Everything as visitors see it.
    pub async fn start(
        db: &DatabaseTransaction,
        post: &posts::Model,
        public: &[files::Model],
    ) -> PluginResult<Self> {
        let copy = copy_entry(db, &post.entry_id).await?;
        let ids: Vec<_> = public.iter().map(|file| &file.id).collect();
        let own = post_edits::Model {
            entry_id: post.entry_id.clone(),
            category_id: post.category_id.clone(),
            pinned: post.pinned,
            publish_at: post.publish_at,
            ends_on: post.ends_on,
            attachments: json!(ids),
            options_edit: post.options_edit,
            options_edited_at: post.options_edited_at,
            options_edited_by: post.options_edited_by.clone(),
        };
        let own = own.into_active_model().reset_all().insert(db).await?;
        Ok(Self {
            own,
            copy,
            added: vec![],
        })
    }

    pub async fn save(&self, db: &impl ConnectionTrait) -> PluginResult<()> {
        self.own.clone().into_active_model().reset_all().update(db).await?;
        Ok(())
    }

    pub fn options(&self) -> Options {
        Options {
            category_id: self.own.category_id.clone(),
            pinned: self.own.pinned,
            publish_at: self.own.publish_at,
            ends_on: self.own.ends_on,
        }
    }

    pub fn choose(&mut self, options: Options, actor: &str) {
        self.own.category_id = options.category_id;
        self.own.pinned = options.pinned;
        self.own.publish_at = options.publish_at;
        self.own.ends_on = options.ends_on;
        self.own.options_edit += 1;
        self.own.options_edited_at = Some(chrono::Utc::now().into());
        self.own.options_edited_by = Some(actor.to_string());
    }

    /// Move the changes into the trash, as a part of their post. Answers the IDs of files
    /// to remove like [`Self::choose_files`].
    pub async fn discard(
        self,
        db: &DatabaseTransaction,
        copies: &ContentRepository<PostFields>,
        trash: Trash,
        actor: &str,
    ) -> PluginResult<Vec<String>> {
        let removed = attachments::discard(db, trash, actor, self.added).await?;
        let own = serde_json::to_value(&self.own).map_err(unreadable)?;
        let entry = &self.own.entry_id;
        copies.delete_part_in(db, trash, actor, &self.copy.id, own, entry).await?;
        post_edits::Entity::delete_by_id(entry).exec(db).await?;
        Ok(removed)
    }

    pub fn options_edit(&self) -> ContentEdit {
        ContentEdit {
            revision: self.own.options_edit,
            edited_at: self.own.options_edited_at.map(|time| time.to_rfc3339()),
            edited_by: self.own.options_edited_by.clone(),
        }
    }

    /// IDs of all its files, in the order in which people see them.
    pub fn file_ids(&self) -> PluginResult<Vec<String>> {
        serde_json::from_value(self.own.attachments.clone()).map_err(unreadable)
    }

    /// All its files, among them those that visitors have already.
    pub fn files(&self, public: &[files::Model]) -> PluginResult<Vec<files::Model>> {
        let known = |id: &String| self.added.iter().chain(public).find(|file| file.id == *id);
        Ok(self.file_ids()?.iter().filter_map(|id| known(id).cloned()).collect())
    }

    /// Other files, or another order. Answers the IDs of those that nothing needs any
    /// more. Pass them to [`attachments::remove_files`] after the transaction.
    pub async fn choose_files(
        &mut self,
        db: &impl ConnectionTrait,
        board: &boards::Model,
        public: &[files::Model],
        wanted: &[String],
    ) -> PluginResult<Vec<String>> {
        attachments::check_choice(wanted, self.file_ids()?.len())?;
        let is_public = |id: &&String| public.iter().any(|file| file.id == **id);
        let added: Vec<_> = wanted.iter().filter(|id| !is_public(id)).cloned().collect();
        let before = std::mem::take(&mut self.added);
        let (added, removed) = assign(db, board, &self.copy.id, before, &added).await?;
        self.added = added;
        self.own.attachments = json!(wanted);
        Ok(removed)
    }
}

/// Let the post say what its changes do, and save it afterwards. Answers the IDs of files to
/// remove like [`Edit::choose_files`].
pub(crate) async fn take_over(
    db: &DatabaseTransaction,
    post: &mut Post,
) -> PluginResult<Vec<String>> {
    let Some(edit) = post.edit.take() else { return Ok(vec![]) };
    let wanted = edit.file_ids()?;
    take_over_copy(db, &edit.copy.id).await?;
    let mut before = std::mem::take(&mut post.files);
    before.extend(edit.added);
    let entry = post.own.entry_id.clone();
    let (files, removed) = assign(db, &post.board.board, &entry, before, &wanted).await?;
    post.files = files;
    post.own.category_id = edit.own.category_id;
    post.own.pinned = edit.own.pinned;
    post.own.publish_at = edit.own.publish_at;
    post.own.ends_on = edit.own.ends_on;
    post.own.options_edit = edit.own.options_edit;
    post.own.options_edited_at = edit.own.options_edited_at;
    post.own.options_edited_by = edit.own.options_edited_by;
    post_edits::Entity::delete_by_id(entry).exec(db).await?;
    Ok(removed)
}

/// Forget the changes. Answers the IDs of files to remove like [`Edit::choose_files`].
pub(crate) async fn forget(
    db: &DatabaseTransaction,
    post: &mut Post,
) -> PluginResult<Vec<String>> {
    let Some(edit) = post.edit.take() else { return Ok(vec![]) };
    drop_copy(db, &edit.copy.id).await?;
    let removed: Vec<_> = edit.added.into_iter().map(|file| file.id).collect();
    attachments::delete(db, &removed).await?;
    post_edits::Entity::delete_by_id(&post.own.entry_id).exec(db).await?;
    Ok(removed)
}

/// A post after its changes are on the site.
pub(crate) struct Finished {
    pub record: ContentRecord<PostFields>,
    /// For an event.
    pub content: ContentSnapshot,
    /// IDs of files to remove like [\`Edit::choose_files\`].
    pub removed: Vec<String>,
}

/// Put the changes on the site, all of them at once, and save the post.
///
/// Whoever calls this has checked that nothing is unfinished. A post that waits for its
/// time gets the other one, and does not wait any longer if that is over. One that visitors
/// have seen already keeps the time from which they did.
pub(crate) async fn finish(
    db: &DatabaseTransaction,
    repository: &ContentRepository<PostFields>,
    clock: &Clock,
    actor: &str,
    post: &mut Post,
    status: PostStatus,
) -> PluginResult<Finished> {
    let planned = post.own.publish_at;
    let removed = take_over(db, post).await?;
    let id = post.own.entry_id.clone();
    let record = if status != PostStatus::Scheduled {
        post.own.publish_at = planned;
        repository.get_in(db, &id).await?
    } else if post.own.publish_at == planned {
        repository.get_in(db, &id).await?
    } else {
        publish(db, repository, clock, actor, post).await?
    };
    let seen = post.is_seen(clock.status_of(&post.own, &record));
    let content = post.tell(repository.snapshot(&record)?, seen);
    post.save(db).await?;
    Ok(Finished { record, content, removed })
}

/// Publish a post at the time that it has, or at once if that is over by now.
pub(crate) async fn publish(
    db: &DatabaseTransaction,
    repository: &ContentRepository<PostFields>,
    clock: &Clock,
    actor: &str,
    post: &mut Post,
) -> PluginResult<ContentRecord<PostFields>> {
    post.own.publish_at = post.own.publish_at.filter(|time| time.to_utc() > clock.now);
    let time = post.own.publish_at.map_or(clock.now, |time| time.to_utc());
    let (record, _) = repository.publish_from(db, actor, &post.own.entry_id, time).await?;
    Ok(record)
}
