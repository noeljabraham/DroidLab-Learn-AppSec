import "./style.css";
export const metadata = { title: "DroidLab · Android Security Academy" };
export default function Root({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en">
      <body>{children}</body>
    </html>
  );
}
