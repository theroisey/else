import type { ButtonHTMLAttributes } from "react";

type Props = ButtonHTMLAttributes<HTMLButtonElement> & {
  variant?: "pri" | "ghost" | "danger";
  size?: "sm";
};

export function Button({ variant, size, className, type = "button", ...rest }: Props) {
  const cls = ["btn", variant, size, className].filter(Boolean).join(" ");
  return <button type={type} className={cls} {...rest} />;
}
