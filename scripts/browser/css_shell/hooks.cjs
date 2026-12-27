'use strict';
// Expectations describe public DOM output independently of the Rust source and
// stylesheet. Count repeatable hooks within their own card, field or branch.
const { expect } = require('playwright/test');

function selectors(parts) {
  return Object.entries(parts).flatMap(([attr, values]) =>
    values.trim().split(/\s+/).map(value => '[data-' + attr + '="' + value + '"]'));
}

async function check(page, root, required, { each = false, unique = false } = {}) {
  const publicParts = selectors(required);
  await expect.poll(async () => page.locator(root).evaluateAll((roots, { publicParts, each, unique }) => {
    if (!roots.length || (!each && roots.length !== 1)) return [{ roots: roots.length }];
    const differences = [];
    for (const [index, host] of roots.entries()) {
      for (const name of publicParts) {
        const count = host.querySelectorAll(name).length;
        if (!count || (unique && count !== 1)) differences.push({ index, name, count });
      }
    }
    return differences;
  }, { publicParts, each, unique }), { message: 'Public hooks in ' + root }).toEqual([]);
  return publicParts;
}

const navigation = {
  layout: 'app-nav-topline app-nav-links',
  slot: 'app-nav-brand app-nav-brand-mark app-nav-toggle manual-refresh-status',
  action: 'activate-home toggle-search toggle-nav', nav: 'feeds settings',
};
const list = {
  layout: `entries-layout entries-main entries-toolbar entries-toolbar-title entries-toolbar-actions
    entry-filters entry-group-toggle entry-status-filters entry-view-options entry-view-options-body
    entry-card entry-groups entry-group entry-group-header entry-date-group entry-source-group entry-list
    entry-bulk-actions status-banner`,
  action: `toggle-entry-selection select-current-page mark-selected-read archive-selected
    open-source-filter filter-read filter-unread filter-unstarred filter-starred
    group-by-time group-by-source toggle-entry-options clear-entry-filters toggle-archived open-directory`,
  slot: 'entry-count entry-visible-count entry-group-meta entry-group-title source-caption pull-refresh page-title',
  feedback: 'live',
};
const directory = {
  layout: `entry-directory-header entry-directory-nav entry-directory-section entry-directory-toggle
    entry-directory-children entry-directory-link entry-directory-branch-heading
    entry-directory-branch-toggle entry-directory-articles`,
  action: 'close-directory toggle-directory-branch',
  slot: 'entry-directory-heading entry-directory-title entry-directory-meta',
};
const dialog = {
  layout: 'dialog-heading dialog-body dialog-actions',
  slot: 'dialog-title',
};
const sources = {
  layout: 'source-choices entry-filters-source-chip',
  slot: 'source-filter-actions source-selection-count',
  action: 'close-source-filter apply-source-filter cancel-source-filter toggle-all-sources',
  field: 'source-search',
};
const feeds = {
  layout: `page-main page-header stats-grid stat-card feed-workbench-single feed-compose-card
    feed-form feed-list feed-card exchange-header exchange-grid exchange-card exchange-card-actions`,
  slot: `card-title page-title feed-compose-card-header page-section-header settings-card-header`,
  field: 'config-text opml-text feed-url-input',
  action: 'refresh-all add-feed export-config import-config export-opml import-opml',
};
const edit = {
  layout: 'feed-edit-form feed-edit-original',
  slot: 'feed-edit-hint feed-original-title',
  field: 'feed-edit-name feed-edit-url',
  action: 'save-feed-edit reset-feed-title cancel-feed-edit close-feed-edit',
};
const inputNames = `theme-mode refresh-interval entries-page-size reader-font-scale
  startup-view archive-after-months custom-css webdav-endpoint webdav-username webdav-password`;
const settings = {
  layout: `page-main page-header settings-grid settings-card settings-card-actions settings-card-section
    settings-form-grid settings-save-region theme-presets theme-gallery theme-card theme-advanced
    theme-lab theme-lab-actions`,
  slot: `page-header-actions page-intro page-title password-field settings-card-section-header
    settings-card-section-title settings-form-grid-item settings-save-feedback settings-save-hint
    settings-save-status theme-advanced-toggle`,
  action: `apply-custom-css clear-custom-css import-custom-css-file export-custom-css-file
    toggle-theme-advanced toggle-password-visibility pull-webdav push-webdav save-settings
    save-webdav-sync open-github-repo`,
  field: inputNames, for: inputNames,
};
const reader = {
  layout: 'reader-shortcut-scope reader-header reader-meta-block reader-body reader-pagination',
  nav: 'back next-feed-entry previous-feed-entry',
  slot: 'reader-title reader-meta reader-body-html',
  meta: 'author source published', action: 'open-original', feedback: 'live',
};
const bar = {
  nav: 'previous-unread-entry next-unread-entry', action: 'mark-read toggle-starred',
};
module.exports = { check, navigation, list, directory, dialog, sources, feeds, edit, settings, reader, bar };
