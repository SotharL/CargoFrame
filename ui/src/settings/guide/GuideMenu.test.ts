import { afterEach, describe, expect, it } from 'vitest';
import { cleanup, render, screen } from '@testing-library/svelte';
import GuideMenu from './GuideMenu.svelte';

afterEach(cleanup);

describe('Guides menu', () => {
  it('lists the guides about CargoFrame and one way to connect a service, not one per service (#96)', () => {
    render(GuideMenu);
    expect(screen.getByRole('button', { name: 'Make your first capture' })).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Connect a service' })).toBeTruthy();
    // each service's guide is on its connection's card
    for (const name of ['Jira', 'Connect Jira', 'Bluesky']) expect(screen.queryByRole('button', { name })).toBeNull();
  });
});
