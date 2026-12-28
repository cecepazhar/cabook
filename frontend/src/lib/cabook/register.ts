// Product settings sections, added through the framework registry.
import { registerSettingsSection } from '$lib/settings/registry';
import HijriSettings from './HijriSettings.svelte';

registerSettingsSection({
  id: 'hijri',
  labelKey: 'cabook.hijriTitle',
  defaultLabel: 'Tanggal hijriah',
  labelId: 'Tanggal hijriah',
  labelEn: 'Hijri dates',
  order: 15,
  component: HijriSettings
});
