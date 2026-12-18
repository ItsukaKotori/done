import type { AiProviderPreset } from '@shared/ai-providers';
import { cn } from '@/lib/utils';

type ProviderId = AiProviderPreset['id'];

/** AI 服务商品牌标记：统一 24px 圆角方片，便于在服务商选择器里快速辨认 */
export function AiProviderIcon({ provider, className }: {
  provider: ProviderId;
  className?: string;
}) {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true" className={cn('size-6 shrink-0', className)}>
      {provider === 'deepseek' && (
        <>
          <rect width="24" height="24" rx="6.5" fill="#4D6BFE" />
          <path
            fill="#fff"
            d="M4.6 13.7c0-3 2.8-5.3 6.5-5.3 2.5 0 4.5 1 5.6 2.6l2.7-1.5-.7 3.1c.4.8.6 1.6.6 2.6-1.2-.7-2.5-.9-3.8-.5-.9 1.8-2.9 2.9-5.3 2.9-3.3 0-5.6-1.4-5.6-3.9Z"
          />
          <circle cx="8.9" cy="12" r=".9" fill="#4D6BFE" />
        </>
      )}
      {provider === 'qwen' && (
        <>
          <rect width="24" height="24" rx="6.5" fill="#615CED" />
          <g stroke="#fff" strokeWidth="2.2" strokeLinecap="round">
            {[0, 60, 120, 180, 240, 300].map((angle) => (
              <path key={angle} d="M12 9.1V5.9" transform={`rotate(${angle} 12 12)`} />
            ))}
          </g>
          <circle cx="12" cy="12" r="1.7" fill="#fff" />
        </>
      )}
      {provider === 'glm' && (
        <>
          <rect width="24" height="24" rx="6.5" fill="#3B5BFF" />
          <path fill="#fff" d="M7 7h10v1.6l-6.4 6.8H17V17H7v-1.6l6.4-6.8H7z" />
        </>
      )}
      {provider === 'kimi' && (
        <>
          <rect width="24" height="24" rx="6.5" fill="#111827" />
          <path
            d="M8.2 6.8v10.4M15.9 6.8l-5.2 5.2 5.6 5.2"
            fill="none"
            stroke="#fff"
            strokeWidth="2.1"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
          <circle cx="17.5" cy="6.9" r="1.5" fill="#7C9DFF" />
        </>
      )}
      {provider === 'custom' && (
        <>
          <rect width="24" height="24" rx="6.5" fill="#4B5563" />
          <g stroke="#fff" strokeWidth="1.7" strokeLinecap="round">
            <path d="M6.6 9h10.8M6.6 15h10.8" />
          </g>
          <circle cx="10" cy="9" r="1.9" fill="#4B5563" stroke="#fff" strokeWidth="1.6" />
          <circle cx="15" cy="15" r="1.9" fill="#4B5563" stroke="#fff" strokeWidth="1.6" />
        </>
      )}
    </svg>
  );
}
