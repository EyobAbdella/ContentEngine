export type SelectorGroup = {
  readonly primary: string;
  readonly fallbacks?: readonly string[];
};

export function selectorCandidates(group: SelectorGroup): readonly string[] {
  return [group.primary, ...(group.fallbacks ?? [])];
}

export const TIKTOK_SELECTORS = {
  pageReady: selectorCandidates({
    primary: '[data-e2e="upload-card"]',
    fallbacks: [
      '[data-e2e="upload-container"]',
      'input[type="file"]',
      "text=/upload/i",
    ],
  }),

  fileInputs: selectorCandidates({
    primary: 'input[type="file"]',
    fallbacks: [
      'input[accept*="video"]',
      '[data-e2e="upload-input"] input[type="file"]',
    ],
  }),

  captionEditors: selectorCandidates({
    primary: '[contenteditable="true"]',
    fallbacks: [
      '[data-e2e="video-caption"] [contenteditable="true"]',
      'div[role="textbox"][contenteditable="true"]',
      "textarea",
    ],
  }),

  publishButtons: selectorCandidates({
    primary: 'button[data-e2e="post_video_button"]',
    fallbacks: [
      'button:has-text("Post")',
      'button:has-text("Publish")',
      '[data-e2e="submit-post"]',
    ],
  }),

  processingIndicators: selectorCandidates({
    primary: "text=/processing|uploading|checking|copyright/i",
    fallbacks: [
      '[data-e2e="upload-status"]',
      '[data-e2e="upload-progress"]',
      '[data-e2e="upload-loading"]',
    ],
  }),

  successIndicators: selectorCandidates({
    primary: "text=/posted|published|your video is being uploaded/i",
    fallbacks: ['[data-e2e="upload-success"]', '[data-e2e="post-success"]'],
  }),

  loginIndicators: selectorCandidates({
    primary: "text=/log in|login|sign in/i",
    fallbacks: [
      'a[href*="/login"]',
      'button:has-text("Log in")',
      'button:has-text("Sign in")',
    ],
  }),

  modalCloseButtons: selectorCandidates({
    primary: 'button[aria-label="Close"]',
    fallbacks: [
      'button:has-text("Close")',
      '[data-e2e="modal-close-inner-button"]',
      '[data-e2e="close-button"]',
    ],
  }),

  discardDraftButtons: selectorCandidates({
    primary: 'button:has-text("Discard")',
    fallbacks: ['button:has-text("Leave")', '[data-e2e="discard-button"]'],
  }),
} as const;

export type TikTokSelectors = typeof TIKTOK_SELECTORS;
