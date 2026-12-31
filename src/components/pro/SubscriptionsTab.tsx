import { useState, type FormEvent } from 'react';
import { AnimatePresence, motion, useReducedMotion } from 'framer-motion';
import { QrCode } from 'lucide-react';
import { useAether } from '../../state/AetherContext';
import { useFeatures } from '../../state/FeaturesContext';
import { useI18n } from '../../i18n';
import { AETHER_EASE_VELVET } from '../../motion/presets';

function formatGb(bytes: number): string {
  if (bytes <= 0) return '0 GB';
  return `${(bytes / 1_073_741_824).toFixed(1)} GB`;
}

function formatDaysLeft(expireUnix: number | null): string | null {
  if (!expireUnix) return null;
  const diffDays = Math.ceil((expireUnix * 1000 - Date.now()) / 86_400_000);
  if (diffDays < 0) return 'Expired';
  if (diffDays === 0) return 'Today';
  return `${diffDays}d`;
}

function formatRelativeTime(isoString?: string): string {
  if (!isoString) return 'Never';
  const diffMs = Date.now() - new Date(isoString).getTime();
  const mins = Math.floor(diffMs / 60_000);
  if (mins < 1) return 'just now';
  if (mins < 60) return `${mins}m ago`;
  const hrs = Math.floor(mins / 60);
  if (hrs < 24) return `${hrs}h ago`;
  const days = Math.floor(hrs / 24);
  return `${days}d ago`;
}

export function SubscriptionsTab() {
  const { groups, updateSubscription, addGroup, deleteGroup } = useAether();
  const { subscriptionInfo, refreshSubscriptionInfo, rememberSubscriptionUrl, openQrShow } = useFeatures();
  const { t } = useI18n();
  const prefersReducedMotion = Boolean(useReducedMotion());

  const [syncingId, setSyncingId] = useState<number | null>(null);
  const [formOpen, setFormOpen] = useState(false);
  const [name, setName] = useState('');
  const [url, setUrl] = useState('');
  const [formError, setFormError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  const handleSync = async (groupId: number) => {
    if (syncingId !== null) return;
    setSyncingId(groupId);
    try {
      await updateSubscription(groupId);
      await refreshSubscriptionInfo(groupId);
    } finally {
      setSyncingId(null);
    }
  };

  const handleAdd = async (event: FormEvent) => {
    event.preventDefault();
    const trimmedName = name.trim();
    const trimmedUrl = url.trim();
    if (!trimmedName) {
      setFormError('Group name is required.');
      return;
    }
    if (trimmedUrl && !/^https?:\/\//i.test(trimmedUrl)) {
      setFormError('Subscription URL must start with http:// or https://.');
      return;
    }

    setSubmitting(true);
    setFormError(null);
    try {
      await addGroup(trimmedName, trimmedUrl || undefined);
      if (trimmedUrl) {
        rememberSubscriptionUrl(groups.length + 1, trimmedUrl);
      }
      setName('');
      setUrl('');
      setFormOpen(false);
    } finally {
      setSubmitting(false);
    }
  };

  const handleCancel = () => {
    setFormOpen(false);
    setName('');
    setUrl('');
    setFormError(null);
  };

  return (
    <div className="flex flex-col flex-1 min-h-full">
      {groups.length === 0 ? (
        <div className="py-12 text-center">
          <p className="text-[13px] text-[#8A8A94]">No groups configured.</p>
        </div>
      ) : (
        <div className="flex flex-col">
          {groups.map((group) => {
            const isSyncing = syncingId === group.id;
            const profileWord =
              group.profileCount === 1 ? 'profile' : 'profiles';
            const subInfo = subscriptionInfo[group.id];
            const usedBytes = subInfo ? subInfo.uploadBytes + subInfo.downloadBytes : 0;
            const totalBytes = subInfo?.totalBytes ?? 0;
            const pct = totalBytes > 0 ? Math.min(100, Math.round((usedBytes / totalBytes) * 100)) : 0;
            const daysLeft = subInfo ? formatDaysLeft(subInfo.expireUnix) : null;

            return (
              <div
                key={group.id}
                className="py-3 flex flex-col gap-1.5 border-b border-[var(--border-hairline)]"
              >
                <div className="flex items-center justify-between gap-4">
                  <div className="min-w-0">
                    <div className="text-[13.5px] font-normal text-[var(--text-primary)] leading-[1.25] truncate">
                      {group.name}
                    </div>
                    <div className="text-[11.5px] text-[var(--text-muted)] tabular-nums leading-[1.3] mt-0.5 truncate">
                      {group.profileCount} {profileWord} · {formatRelativeTime(group.lastUpdatedAt)}
                      {subInfo && totalBytes > 0
                        ? ` · ${formatGb(usedBytes)} / ${formatGb(totalBytes)}${daysLeft ? ` · ${daysLeft}` : ''}`
                        : ''}
                    </div>
                  </div>

                  <div className="flex items-center gap-3.5 shrink-0">
                    {group.url && (
                      <button
                        type="button"
                        aria-label={`Show QR for ${group.name}`}
                        onClick={() => openQrShow(group.name, group.url!)}
                        className="text-[var(--text-muted)] hover:text-[var(--text-primary)] transition-colors"
                      >
                        <QrCode className="h-3.5 w-3.5" strokeWidth={1.5} />
                      </button>
                    )}
                    {group.isSubscription && (
                      <button
                        type="button"
                        disabled={isSyncing}
                        onClick={() => void handleSync(group.id)}
                        className={`text-[12px] transition-colors ${
                          isSyncing
                            ? 'text-[var(--text-dim)]'
                            : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
                        }`}
                      >
                        {isSyncing ? '...' : t.subscriptions.sync}
                      </button>
                    )}
                    {groups.length > 1 && (
                      <button
                        type="button"
                        aria-label={`Delete group ${group.name}`}
                        onClick={() => void deleteGroup(group.id)}
                        className="text-[12px] text-[var(--text-muted)] hover:text-[#C06C6C] transition-colors"
                      >
                        Delete
                      </button>
                    )}
                  </div>
                </div>

                {subInfo && totalBytes > 0 && (
                  <div className="h-[1.5px] w-full rounded-full bg-[var(--border-hairline)] overflow-hidden">
                    <div
                      className="h-full transition-all duration-300"
                      style={{
                        width: `${pct}%`,
                        backgroundColor: 'var(--accent-color)',
                        opacity: 0.72,
                      }}
                    />
                  </div>
                )}
              </div>
            );
          })}
        </div>
      )}

      {/* + Add Group trigger or inline minimal form */}
      <div className="mt-4">
        <AnimatePresence mode="wait">
          {!formOpen ? (
            <motion.button
              key="add-trigger"
              type="button"
              initial={{ opacity: 0 }}
              animate={{ opacity: 1 }}
              exit={{ opacity: 0 }}
              transition={{ duration: 0.14 }}
              onClick={() => setFormOpen(true)}
              className="text-[11.5px] text-[#5E5E68] hover:text-[#D0D0D8] transition-colors tracking-[0.01em]"
            >
              + Add Group
            </motion.button>
          ) : (
            <motion.form
              key="add-form"
              onSubmit={(event) => void handleAdd(event)}
              initial={prefersReducedMotion ? { opacity: 0 } : { opacity: 0, y: 6 }}
              animate={{ opacity: 1, y: 0 }}
              exit={prefersReducedMotion ? { opacity: 0 } : { opacity: 0, y: -4 }}
              transition={{ duration: 0.2, ease: AETHER_EASE_VELVET }}
              className="pt-2 pb-4 border-b border-white/[0.06] flex flex-col gap-3"
            >
              <input
                type="text"
                autoFocus
                value={name}
                onChange={(event) => {
                  setName(event.target.value);
                  if (formError) setFormError(null);
                }}
                onKeyDown={(event) => {
                  if (event.key === 'Escape') handleCancel();
                }}
                placeholder="Name"
                aria-label="Group name"
                className="w-full bg-transparent border-b border-white/[0.12] focus:border-white/[0.32] py-2 text-[13px] text-[#F4F4F6] placeholder:text-[#4E4E58] transition-colors focus-visible:shadow-none focus-visible:outline-none"
              />
              <input
                type="text"
                value={url}
                onChange={(event) => {
                  setUrl(event.target.value);
                  if (formError) setFormError(null);
                }}
                onKeyDown={(event) => {
                  if (event.key === 'Escape') handleCancel();
                }}
                placeholder="Subscription URL (optional)"
                aria-label="Subscription URL"
                className="w-full bg-transparent border-b border-white/[0.12] focus:border-white/[0.32] py-2 font-mono text-[11.5px] text-[#DCDCE2] placeholder:text-[#4E4E58] transition-colors focus-visible:shadow-none focus-visible:outline-none"
              />
              {formError && (
                <p className="text-[11px] text-[#C06C6C]">{formError}</p>
              )}
              <div className="flex items-center justify-end gap-5 pt-1">
                <button
                  type="button"
                  onClick={handleCancel}
                  className="text-[12px] text-[#6E6E78] hover:text-[#C4C4CE] transition-colors"
                >
                  Cancel
                </button>
                <button
                  type="submit"
                  disabled={submitting}
                  className="text-[12px] font-medium text-[#F4F4F6] hover:text-white disabled:text-[#5E5E68] border-b border-white/[0.32] pb-0.5 transition-colors"
                >
                  {submitting ? 'Adding...' : 'Add'}
                </button>
              </div>
            </motion.form>
          )}
        </AnimatePresence>
      </div>
    </div>
  );
}
