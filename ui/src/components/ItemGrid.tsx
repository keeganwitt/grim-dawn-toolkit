import type { GridItemView } from "../types";

export function rarityClass(rarity: string | null | undefined): string {
  switch (rarity) {
    case "Legendary":
      return "rarity-legendary";
    case "Epic":
      return "rarity-epic";
    case "Rare":
      return "rarity-rare";
    case "Magical":
      return "rarity-magical";
    case "Quest":
      return "rarity-quest";
    default:
      return "";
  }
}

interface ItemGridProps {
  width: number;
  height: number;
  items: GridItemView[];
  cellSize?: number;
  selectedIndex?: number | null;
  onSelect?: (item: GridItemView) => void;
  onHover?: (item: GridItemView) => void;
}

export function ItemGrid({
  width,
  height,
  items,
  cellSize = 36,
  selectedIndex = null,
  onSelect,
  onHover,
}: ItemGridProps) {
  const safeW = Math.max(1, width);
  const safeH = Math.max(1, height);

  return (
    <div
      className="gd-item-grid"
      style={{
        width: safeW * cellSize,
        height: safeH * cellSize,
        backgroundSize: `${cellSize}px ${cellSize}px`,
      }}
    >
      {items.map((item) => {
        const isSelected = selectedIndex === item.index;
        return (
          <button
            key={`${item.index}-${item.x}-${item.y}`}
            type="button"
            className={`gd-grid-item ${rarityClass(item.rarity)} ${isSelected ? "selected" : ""}`}
            style={{
              left: item.x * cellSize,
              top: item.y * cellSize,
              width: item.width * cellSize,
              height: item.height * cellSize,
            }}
            title={`${item.display_name}${item.stack_count > 1 ? ` (x${item.stack_count})` : ""}`}
            onMouseEnter={() => onHover?.(item)}
            onClick={() => onSelect?.(item)}
          >
            {item.icon_data_url ? (
              <img src={item.icon_data_url} alt={item.display_name} draggable={false} />
            ) : (
              <span className="gd-grid-item-fallback">{item.base_name.slice(0, 6)}</span>
            )}
            {item.stack_count > 1 && (
              <span className="gd-grid-item-stack">{item.stack_count}</span>
            )}
          </button>
        );
      })}
    </div>
  );
}
