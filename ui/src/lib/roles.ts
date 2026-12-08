import type { Block } from './types';
import { t } from './i18n/index.svelte';

type Text = Extract<Block, { type: 'text' }>;

/** The small label a text block wears for its role; plain text wears none. */
export function roleTag(role: Text['role']): string {
  switch (role) {
    case 'prompt':
      return t('Prompt');
    case 'zip_name':
      return t('Zip name');
    case 'screenshot_name':
      return t('Screenshot name');
    case 'recording_name':
      return t('Recording name');
    default:
      return '';
  }
}

/** What the Role field in the builder says about each role. */
export function roleHint(role: Text['role']): string {
  switch (role) {
    case 'prompt':
      return t('The text sent to an AI chat. A sharing button to Claude needs one.');
    case 'zip_name':
      return t('The name of the zip saved on this computer (when a button saves locally, or a send fails and a copy is kept). Only the first one in the layout is used; empty keeps the dated name.');
    case 'screenshot_name':
      return t('The name the screenshot is sent and kept under, made of values such as {capture.date}_{project.name}_Screenshot; .png is added. Only the first one is used; empty keeps screenshot.png.');
    case 'recording_name':
      return t('The name the recording is sent and kept under, made of values such as {capture.date}_{project.name}_Recording; .mp4 is added. Only the first one is used; empty keeps recording.mp4.');
    default:
      return t('Plain notes that are sent along with the capture.');
  }
}
