import { describe, it, expect, beforeEach } from 'vitest';
import { navItems, primaryNavItem, getNavigationConfig } from '$lib/navItems';
import { setSessionPermissionsForTest, resetSessionPermissions } from '$lib/stores/session.svelte';
import { GENERATED_NAV_ITEMS } from '$lib/generated/nav';

const MENUS = ['hari-ini', 'rak', 'pembaca', 'hana'];

describe('CABook navigation', () => {
  beforeEach(() => {
    resetSessionPermissions();
  });

  it('the owner sees the four menus in order', () => {
    setSessionPermissionsForTest(['*']);
    expect(navItems().map((i) => i.key)).toEqual(MENUS);
    expect(GENERATED_NAV_ITEMS.length).toBe(MENUS.length);
  });

  it('a restricted session only sees what it may view', () => {
    setSessionPermissionsForTest(['rak:view']);
    expect(navItems().map((i) => i.key)).toEqual(['rak']);
  });

  it('empty permissions returns no items', () => {
    setSessionPermissionsForTest([]);
    expect(navItems()).toEqual([]);
  });

  it('Today is the primary action', () => {
    setSessionPermissionsForTest(['*']);
    expect(getNavigationConfig().primaryAction).toBe('hari-ini');
    expect(primaryNavItem()?.key).toBe('hari-ini');
    expect(navItems()[0]?.isPrimary).toBe(true);
  });

  it('every entry routes to /<key>, has a translated label and a route on disk', () => {
    setSessionPermissionsForTest(['*']);
    const pages = import.meta.glob('/src/routes/*/+page.svelte');
    for (const item of navItems()) {
      expect(item.href).toBe(`/${item.key}`);
      expect(item.label, item.key).not.toMatch(/^nav\./);
      expect(pages[`/src/routes/${item.key}/+page.svelte`], `no route for ${item.key}`).toBeTruthy();
    }
  });
});
