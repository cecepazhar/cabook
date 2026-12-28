<script lang="ts">
  import { t } from '$lib/i18n/index.svelte';
  import { EmptyState, PageContainer, PageHeader } from '@cecepazhar/caui';
</script>

<PageContainer surface="none">
  <PageHeader title={t('nav.hana')} />
  <EmptyState title={t('cabook.underConstruction')} />
</PageContainer>
