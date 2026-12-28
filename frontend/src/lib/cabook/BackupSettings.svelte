<script lang="ts">
  import { open, save } from '@tauri-apps/plugin-dialog';
  import { t } from '$lib/i18n/index.svelte';
  import { invoke_cabookBackup, invoke_cabookLock } from '$lib/api/generated_bindings';
  import { errorText } from './autosave';

  type Status = { folder: string | null; last: number | null; error: string | null; remind: boolean };

  let status = $state<Status | null>(null);
  let locked = $state(false);
  let password = $state('');
  let repeat = $state('');
  let library = $state(false);
  let lockPassword = $state('');
  let words = $state('');
  let typed = $state('');
  let busy = $state(false);
  let message = $state('');
  let failure = $state('');

  const date = (ms: number) => new Date(ms).toLocaleString(document.documentElement.lang || 'id');
  const filters = [{ name: 'CABook', extensions: ['cabook'] }];

  async function run(action: () => Promise<void>) {
    busy = true;
    message = '';
    failure = '';
    try {
      await action();
    } catch (e) {
      failure = errorText(e);
    } finally {
      busy = false;
    }
  }

  const load = () =>
    run(async () => {
      status = (await invoke_cabookBackup({ op: 'status' })) as Status;
      locked = (await invoke_cabookLock({ op: 'status' })).enabled;
    });
  void load();

  /** A new password is typed twice: a typo would make the file impossible to open. */
  function newPassword(): string {
    if (password !== repeat) throw new Error(t('cabook.passwordMismatch'));
    return password;
  }

  const backUp = () =>
    run(async () => {
      const chosen = newPassword();
      const day = new Date().toISOString().slice(0, 10);
      const path = await save({ defaultPath: `cabook-${day}.cabook`, filters });
      if (!path) return;
      status = await invoke_cabookBackup({ op: 'create', path, password: chosen, include_library: library });
      message = t('cabook.backupDone', { path });
    });

  const schedule = () =>
    run(async () => {
      const chosen = newPassword();
      const folder = await open({ directory: true });
      if (typeof folder !== 'string') return;
      status = await invoke_cabookBackup({ op: 'schedule', folder, password: chosen });
      message = t('cabook.weeklyOn');
    });

  const unschedule = () =>
    run(async () => {
      status = await invoke_cabookBackup({ op: 'unschedule' });
    });

  const restore = () =>
    run(async () => {
      const path = await open({ filters });
      if (typeof path !== 'string') return;
      if (!confirm(t('cabook.restoreConfirm'))) return;
      await invoke_cabookBackup({ op: 'restore', path, password });
      location.assign('/hari-ini');
    });

  const prepare = () =>
    run(async () => {
      words = (await invoke_cabookLock({ op: 'prepare', password: lockPassword })).words;
      typed = '';
    });

  const confirmLock = () =>
    run(async () => {
      locked = (await invoke_cabookLock({ op: 'confirm', words: typed })).enabled;
      words = typed = lockPassword = '';
      message = t('cabook.lockOn');
    });

  const unlock = () =>
    run(async () => {
      locked = (await invoke_cabookLock({ op: 'disable', password: lockPassword })).enabled;
      lockPassword = '';
      message = t('cabook.lockOff');
    });

  const button = 'rounded-md border border-[var(--ca-border)] px-3 py-1 text-sm disabled:opacity-40';
  const field = `${button} min-w-64 bg-transparent`;
</script>

<div aria-live="polite" class="text-sm">
  {#if message}<p>{message}</p>{/if}
  {#if failure}<p role="alert">{failure}</p>{/if}
</div>

<section class="mb-6">
  <h3 class="m-0 text-base font-semibold">{t('cabook.backupTitle')}</h3>
  <p class="text-sm text-[var(--ca-text-muted)]">{t('cabook.backupHelp')}</p>
  <p class="text-sm">{status?.last ? t('cabook.lastBackup', { date: date(status.last) }) : t('cabook.neverBackedUp')}</p>
  {#if status?.error}<p class="text-sm" role="alert">{t('cabook.weeklyFailed', { error: status.error })}</p>{/if}
  <div class="flex flex-wrap items-center gap-2">
    <input type="password" class={field} bind:value={password} aria-label={t('cabook.backupPassword')} placeholder={t('cabook.backupPassword')} autocomplete="new-password" />
    <input type="password" class={field} bind:value={repeat} aria-label={t('cabook.repeatPassword')} placeholder={t('cabook.repeatPassword')} autocomplete="new-password" />
  </div>
  <label class="mt-2 flex items-center gap-1 text-sm"><input type="checkbox" bind:checked={library} /> {t('cabook.includeLibrary')}</label>
  <div class="mt-2 flex flex-wrap gap-2">
    <button type="button" class={button} disabled={busy || password.length < 12} onclick={backUp}>{t('cabook.backupNow')}</button>
    <button type="button" class={button} disabled={busy || password.length < 12} onclick={schedule}>{t('cabook.weekly')}</button>
    {#if status?.folder}<button type="button" class={button} disabled={busy} onclick={unschedule}>{t('cabook.weeklyStop')}</button>{/if}
    <button type="button" class={button} disabled={busy || !password} onclick={restore}>{t('cabook.restore')}</button>
  </div>
  {#if status?.folder}<p class="text-sm">{t('cabook.weeklyFolder', { folder: status.folder })}</p>{/if}
</section>

<section>
  <h3 class="m-0 text-base font-semibold">{t('cabook.lockTitle')}</h3>
  <p class="text-sm text-[var(--ca-text-muted)]">{locked ? t('cabook.lockIsOn') : t('cabook.lockHelp')}</p>
  {#if words}
    <p class="text-sm">{t('cabook.writeWords')}</p>
    <ol class="grid max-w-xl grid-cols-4 gap-x-4 select-text font-mono text-sm">
      {#each words.split(' ') as word, i (i)}<li>{word}</li>{/each}
    </ol>
    <textarea class="{field} w-full max-w-xl" rows="3" bind:value={typed} aria-label={t('cabook.typeWords')} placeholder={t('cabook.typeWords')}></textarea>
    <div class="flex gap-2">
      <button type="button" class={button} disabled={busy || !typed.trim()} onclick={confirmLock}>{t('cabook.turnLockOn')}</button>
      <button type="button" class={button} onclick={() => (words = '')}>{t('cabook.cancel')}</button>
    </div>
  {:else}
    <div class="flex flex-wrap gap-2">
      <input type="password" class={field} bind:value={lockPassword} aria-label={t('cabook.lockPassword')} placeholder={t('cabook.lockPassword')} />
      {#if locked}
        <button type="button" class={button} disabled={busy || !lockPassword} onclick={unlock}>{t('cabook.turnLockOff')}</button>
      {:else}
        <button type="button" class={button} disabled={busy || lockPassword.length < 12} onclick={prepare}>{t('cabook.makeCode')}</button>
      {/if}
    </div>
  {/if}
</section>
