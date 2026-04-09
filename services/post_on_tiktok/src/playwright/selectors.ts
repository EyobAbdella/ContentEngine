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
      '[data-e2e="upload-page"]',
      '[data-e2e="upload-wrapper"]',
      '[data-e2e="upload-content"]',
      '[data-e2e="upload-button"]',
      'input[type="file"]',
      "text=/upload video|select video|drag and drop|choose video/i",
    ],
  }),

  uploadIframes: selectorCandidates({
    primary: "iframe",
    fallbacks: ['iframe[src*="upload"]', 'iframe[title*="upload" i]'],
  }),

  fileInputs: selectorCandidates({
    primary: 'input[type="file"]',
    fallbacks: [
      'input[accept*="video"]',
      'input[accept*="mp4"]',
      '[data-e2e="upload-input"] input[type="file"]',
      '[data-e2e="upload-card"] input[type="file"]',
      'form input[type="file"]',
    ],
  }),

  uploadDropzones: selectorCandidates({
    primary: '[data-e2e="upload-card"]',
    fallbacks: [
      '[data-e2e="upload-container"]',
      '[data-e2e="upload-button"]',
      '[data-e2e="upload-box"]',
      '[data-e2e="upload-area"]',
      "text=/drag and drop|select video|upload video/i",
    ],
  }),

  captionEditors: selectorCandidates({
    primary: '[contenteditable="true"]',
    fallbacks: [
      '[data-e2e="video-caption"] [contenteditable="true"]',
      '[data-e2e="video-caption"] div[role="textbox"]',
      'div[role="textbox"][contenteditable="true"]',
      '[data-e2e="caption-container"] [contenteditable="true"]',
      '[aria-label*="caption" i]',
      "textarea",
    ],
  }),

  captionContainers: selectorCandidates({
    primary: '[data-e2e="video-caption"]',
    fallbacks: [
      '[data-e2e="caption-container"]',
      '[data-e2e="video-caption-editor"]',
      '[class*="caption" i]',
      "label:has-text('Caption')",
      "text=/caption/i",
    ],
  }),

  publishButtons: selectorCandidates({
    primary: 'button[data-e2e="post_video_button"]',
    fallbacks: [
      '[data-e2e="submit-post"]',
      'button:has-text("Post")',
      'button:has-text("Publish")',
      'button:has-text("Post now")',
      'button[type="submit"]',
    ],
  }),

  processingIndicators: selectorCandidates({
    primary:
      "text=/processing|uploading|checking|copyright|transcoding|analyzing/i",
    fallbacks: [
      '[data-e2e="upload-status"]',
      '[data-e2e="upload-progress"]',
      '[data-e2e="upload-loading"]',
      '[role="progressbar"]',
      "[aria-valuenow]",
      "text=/uploaded to 100%|processing video|preparing video/i",
    ],
  }),

  uploadCompleteIndicators: selectorCandidates({
    primary: "text=/uploaded|preview|cover|thumbnail|video cover/i",
    fallbacks: [
      '[data-e2e="upload-success"]',
      '[data-e2e="video-preview"]',
      '[data-e2e="cover-selector"]',
      "video",
      "canvas",
    ],
  }),

  successIndicators: selectorCandidates({
    primary:
      "text=/posted|published|your video is being uploaded|upload complete/i",
    fallbacks: [
      '[data-e2e="upload-success"]',
      '[data-e2e="post-success"]',
      '[data-e2e="publish-success"]',
      "text=/video has been posted|post successful/i",
    ],
  }),

  loginIndicators: selectorCandidates({
    primary: "text=/log in|login|sign in/i",
    fallbacks: [
      'a[href*="/login"]',
      'button:has-text("Log in")',
      'button:has-text("Sign in")',
      '[data-e2e="login-button"]',
      "#loginContainer",
    ],
  }),

  challengeIndicators: selectorCandidates({
    primary:
      "text=/verify|verification|security check|suspicious activity|captcha/i",
    fallbacks: [
      'iframe[src*="captcha"]',
      '[data-e2e="captcha"]',
      '[id*="captcha" i]',
      '[class*="captcha" i]',
      "text=/slide to verify|complete the puzzle/i",
    ],
  }),

  accountRestrictionIndicators: selectorCandidates({
    primary:
      "text=/not eligible|temporarily unavailable|try again later|too many attempts/i",
    fallbacks: [
      "text=/upload failed|unable to upload|post failed/i",
      '[data-e2e="toast-notice"]',
      '[role="alert"]',
      '[aria-live="assertive"]',
    ],
  }),

  modalCloseButtons: selectorCandidates({
    primary: 'button[aria-label="Close"]',
    fallbacks: [
      'button:has-text("Close")',
      '[data-e2e="modal-close-inner-button"]',
      '[data-e2e="close-button"]',
      '[aria-label*="dismiss" i]',
      'button[aria-label*="close" i]',
    ],
  }),

  discardDraftButtons: selectorCandidates({
    primary: 'button:has-text("Discard")',
    fallbacks: [
      'button:has-text("Leave")',
      '[data-e2e="discard-button"]',
      'button:has-text("Discard draft")',
    ],
  }),

  genericAlerts: selectorCandidates({
    primary: '[role="alert"]',
    fallbacks: [
      '[aria-live="assertive"]',
      '[data-e2e="toast-notice"]',
      '[data-e2e="notification"]',
      '[class*="toast" i]',
      '[class*="alert" i]',
    ],
  }),
} as const;

export type TikTokSelectors = typeof TIKTOK_SELECTORS;
