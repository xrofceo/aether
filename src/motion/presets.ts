import type { Transition, Variants } from 'framer-motion';

export const AETHER_SPRING = {
  type: 'spring' as const,
  stiffness: 360,
  damping: 32,
  mass: 0.8,
};

export const AETHER_SPRING_SNAPPY = {
  type: 'spring' as const,
  stiffness: 460,
  damping: 38,
  mass: 0.7,
};

export const AETHER_EASE_VELVET = [0.22, 1, 0.36, 1] as const;

export const AETHER_DURATION = {
  instant: 0.14,
  fast: 0.22,
  normal: 0.34,
  expand: 0.42,
  rowStagger: 0.035,
} as const;

// Backwards-compatible aliases from Phase 1 scaffold
export const LUXURY_SPRING = AETHER_SPRING;
export const VELVET_EASE = AETHER_EASE_VELVET;

export const ORB_INTERACTION = {
  whileHover: { scale: 1.025 },
  whileTap: { scale: 0.96 },
  transition: AETHER_SPRING,
};

export const PRO_PANEL_TRANSITION: Transition = {
  duration: 0.38,
  ease: AETHER_EASE_VELVET,
};

export const PRO_PANEL_VARIANTS: Variants = {
  hidden: {
    opacity: 0,
    x: 16,
    filter: 'blur(6px)',
  },
  visible: {
    opacity: 1,
    x: 0,
    filter: 'blur(0px)',
    transition: {
      ...PRO_PANEL_TRANSITION,
      delay: 0.05,
    },
  },
  exit: {
    opacity: 0,
    x: 10,
    filter: 'blur(4px)',
    transition: { duration: 0.18, ease: AETHER_EASE_VELVET },
  },
};

export const TAB_CONTENT_VARIANTS: Variants = {
  hidden: {
    opacity: 0,
    y: 5,
    filter: 'blur(2px)',
  },
  visible: {
    opacity: 1,
    y: 0,
    filter: 'blur(0px)',
    transition: { duration: 0.22, ease: AETHER_EASE_VELVET },
  },
  exit: {
    opacity: 0,
    y: -3,
    filter: 'blur(2px)',
    transition: { duration: 0.14, ease: AETHER_EASE_VELVET },
  },
};

export const ROW_CASCADE_CONTAINER: Variants = {
  hidden: { opacity: 0 },
  visible: {
    opacity: 1,
    transition: {
      staggerChildren: 0.035,
      delayChildren: 0.03,
    },
  },
};

export const ROW_CASCADE_ITEM: Variants = {
  hidden: { opacity: 0, y: 6 },
  visible: {
    opacity: 1,
    y: 0,
    transition: { duration: 0.26, ease: AETHER_EASE_VELVET },
  },
};

export const TAB_HAIRLINE_TRANSITION: Transition = AETHER_SPRING_SNAPPY;

export const MODAL_BACKDROP_VARIANTS: Variants = {
  hidden: { opacity: 0 },
  visible: { opacity: 1, transition: { duration: 0.18, ease: AETHER_EASE_VELVET } },
  exit: { opacity: 0, transition: { duration: 0.14, ease: AETHER_EASE_VELVET } },
};

export const MODAL_PANEL_VARIANTS: Variants = {
  hidden: { opacity: 0, scale: 0.97, y: 8 },
  visible: {
    opacity: 1,
    scale: 1,
    y: 0,
    transition: AETHER_SPRING,
  },
  exit: {
    opacity: 0,
    scale: 0.975,
    y: 6,
    transition: { duration: 0.14, ease: AETHER_EASE_VELVET },
  },
};
