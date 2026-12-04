import { useLayoutEffect, useRef, useState } from "react";

interface MiddleEllipsisProps {
  text: string;
  className?: string;
}

const ELLIPSIS = "…";
let measuringContext: CanvasRenderingContext2D | null = null;

function measureWidth(text: string, font: string): number {
  measuringContext ??= document.createElement("canvas").getContext("2d");
  if (!measuringContext) return 0;
  measuringContext.font = font;
  return measuringContext.measureText(text).width;
}

/** Keeps `visibleCharacters` characters, split between the start and the end of `text`. */
function shortenInMiddle(text: string, visibleCharacters: number): string {
  const headLength = Math.ceil(visibleCharacters / 2);
  const tailLength = visibleCharacters - headLength;
  return text.slice(0, headLength) + ELLIPSIS + (tailLength > 0 ? text.slice(-tailLength) : "");
}

/** Finds the longest middle-shortened version of `text` that fits within `maxWidth`. */
function fitInMiddle(text: string, maxWidth: number, font: string): string {
  if (maxWidth <= 0 || measureWidth(text, font) <= maxWidth) return text;
  let low = 0;
  let high = text.length - 1;
  while (low < high) {
    const middle = Math.ceil((low + high) / 2);
    if (measureWidth(shortenInMiddle(text, middle), font) <= maxWidth) low = middle;
    else high = middle - 1;
  }
  return shortenInMiddle(text, low);
}

/**
 * Shows long text with the ellipsis in the middle (`C:\Users\Ad…\Android\Sdk`) so both the
 * start and the end stay readable. Recalculates whenever the available width changes.
 */
export function MiddleEllipsis({ text, className = "" }: MiddleEllipsisProps) {
  const elementRef = useRef<HTMLSpanElement>(null);
  const [displayText, setDisplayText] = useState(text);

  useLayoutEffect(() => {
    const element = elementRef.current;
    if (!element) return;

    const update = () => {
      const style = getComputedStyle(element);
      const font = `${style.fontStyle} ${style.fontWeight} ${style.fontSize} ${style.fontFamily}`;
      setDisplayText(fitInMiddle(text, element.clientWidth, font));
    };

    update();
    const observer = new ResizeObserver(update);
    observer.observe(element);
    // Re-measure once web fonts finish loading, since they change text widths.
    void document.fonts?.ready.then(update);
    return () => observer.disconnect();
  }, [text]);

  return (
    <span
      ref={elementRef}
      className={`block min-w-0 overflow-hidden whitespace-nowrap ${className}`}
      title={displayText === text ? undefined : text}
    >
      {displayText}
    </span>
  );
}
