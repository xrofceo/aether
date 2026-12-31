import { useState, type FormEvent } from 'react';
import { AnimatePresence, motion, useReducedMotion } from 'framer-motion';
import { useAether } from '../../state/AetherContext';
import { AETHER_EASE_VELVET } from '../../motion/presets';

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
            return (
              <div
                key={group.id}
                className="h-[56px] flex items-center justify-between gap-4 border-b border-white/[0.04]"
              >
                <div className="min-w-0">
                  <div className="text-[13.5px] font-normal text-[#E8E8EE] leading-[1.25] truncate">
                    {group.name}
                  </div>
                  <div className="text-[11.5px] text-[#6E6E78] tabular-nums leading-[1.3] mt-0.5 truncate">
                    {group.profileCount} {profileWord} · Updated{' '}
                    {formatRelativeTime(group.lastUpdatedAt)}
                  </div>
                </div>

                <div className="flex items-center gap-4 shrink-0">
                  {group.isSubscription && (
                    <button
                      type="button"
                      disabled={isSyncing}
                      onClick={() => void handleSync(group.id)}
                      className={`text-[12px] transition-colors ${
                        isSyncing
                          ? 'text-[#5E5E68]'
                          : 'text-[#8E8E98] hover:text-[#F4F4F6]'
                      }`}
                    >
                      {isSyncing ? 'Syncing...' : 'Sync'}
                    </button>
                  )}
                  {groups.length > 1 && (
                    <button
                      type="button"
                      aria-label={`Delete group ${group.name}`}
                      onClick={() => void deleteGroup(group.id)}
                      className="text-[12px] text-[#6E6E78] hover:text-[#C06C6C] transition-colors"
                    >
                      Delete
                    </button>
                  )}
                </div>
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
