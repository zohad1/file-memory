import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import '../base.css';
import { Program } from './Program.tsx';

const root = document.getElementById('root');
if (root) {
  createRoot(root).render(
    <StrictMode>
      <Program />
    </StrictMode>,
  );
}
