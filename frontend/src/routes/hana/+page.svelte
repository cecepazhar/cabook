<script lang="ts">
  import { t } from '$lib/i18n/index.svelte';
  import { PageContainer, PageHeader } from '@cecepazhar/caui';
  import HanaSettings from '$lib/cabook/HanaSettings.svelte';
</script>

<PageContainer surface="none">
  <PageHeader title={t('nav.hana')} />
  <HanaSettings />
</PageContainer>
