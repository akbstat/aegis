import { createTheme } from '@mui/material/styles';

export const compassTheme = createTheme({
  palette: {
    mode: 'dark',
    primary: {
      main: '#00E5FF', // Bright Holographic Cyan (Main HUD screens & borders)
      light: '#84FFFF',
      dark: '#00B8D4',
      contrastText: '#0A1929',
    },
    secondary: {
      main: '#FFB300', // Cockpit Switch Amber / Gold accents
      contrastText: '#0A1929',
    },
    error: {
      main: '#FF2A4B', // Enemy Lock-on / Phase Shift Alert Red
    },
    success: {
      main: '#00E676', // Energy Store / Nominal System Green
    },
    background: {
      default: '#0B1522', // Deep Cockpit Interior Navy-Slate
      paper: 'rgba(13, 43, 69, 0.72)', // Translucent Blue Hologram Glass
    },
    text: {
      primary: '#E0F7FA', // Crisp Ice-White for boot text ("G-U-N-D-A-M")
      secondary: '#4DD0E1', // Glowing Cyan data labels
    },
    divider: 'rgba(0, 229, 255, 0.35)',
  },
  shape: {
    borderRadius: 0, // Replaced with chamfered clip-paths below
  },
  typography: {
    fontFamily: '"Rajdhani", "Orbitron", "Roboto Mono", sans-serif',
    h1: {
      fontFamily: '"Orbitron", sans-serif',
      fontWeight: 800,
      letterSpacing: '0.25em', // Wide tracking like the G-U-N-D-A-M boot screen
      textTransform: 'uppercase',
      color: '#FFFFFF',
      textShadow: '0 0 12px rgba(0, 229, 255, 0.85)',
    },
    h2: {
      fontFamily: '"Orbitron", sans-serif',
      fontWeight: 700,
      letterSpacing: '0.15em',
      textTransform: 'uppercase',
    },
    subtitle1: {
      fontFamily: '"JetBrains Mono", monospace',
      letterSpacing: '0.08em',
      fontSize: '0.85rem',
    },
    button: {
      fontFamily: '"Orbitron", sans-serif',
      fontWeight: 700,
      letterSpacing: '0.12em',
      textTransform: 'uppercase',
    },
  },
  components: {
    MuiCssBaseline: {
      styleOverrides: {
        body: {
          backgroundColor: '#0B1522',
          // Subtle metallic grid & radial cockpit lighting
          backgroundImage: `
            radial-gradient(circle at 50% 35%, rgba(0, 229, 255, 0.12) 0%, rgba(11, 21, 34, 0.95) 75%),
            linear-gradient(rgba(0, 229, 255, 0.04) 1px, transparent 1px),
            linear-gradient(90deg, rgba(0, 229, 255, 0.04) 1px, transparent 1px)
          `,
          backgroundSize: '100% 100%, 32px 32px, 32px 32px',
          backgroundAttachment: 'fixed',
        },
      },
    },
    MuiPaper: {
      styleOverrides: {
        root: {
          backgroundImage: 'none',
          backgroundColor: 'rgba(13, 43, 69, 0.72)',
          backdropFilter: 'blur(10px)',
          border: '1px solid rgba(0, 229, 255, 0.65)',
          boxShadow: 'inset 0 0 20px rgba(0, 229, 255, 0.2), 0 0 15px rgba(0, 229, 255, 0.25)',
          // Chamfered corners matching the top comms windows & center OS panel
          clipPath: 'polygon(14px 0, calc(100% - 14px) 0, 100% 14px, 100% calc(100% - 14px), calc(100% - 14px) 100%, 14px 100%, 0 calc(100% - 14px), 0 14px)',
        },
      },
    },
    MuiButton: {
      styleOverrides: {
        root: {
          padding: '8px 24px',
          clipPath: 'polygon(8px 0, 100% 0, 100% calc(100% - 8px), calc(100% - 8px) 100%, 0 100%, 0 8px)',
          transition: 'all 0.2s ease',
        },
      },
      variants: [
        {
          props: { variant: 'contained', color: 'primary' },
          style: {
            backgroundColor: 'rgba(0, 229, 255, 0.2)',
            color: '#E0F7FA',
            border: '1px solid #00E5FF',
            boxShadow: 'inset 0 0 10px rgba(0, 229, 255, 0.4)',
            '&:hover': {
              backgroundColor: '#00E5FF',
              color: '#0B1522',
              boxShadow: '0 0 20px rgba(0, 229, 255, 0.7)',
            },
          },
        },
        {
          props: { variant: 'contained', color: 'secondary' },
          style: {
            // Styled like the physical yellow toggle switches on the lower console
            backgroundColor: '#FFB300',
            color: '#0B1522',
            boxShadow: '0 0 12px rgba(255, 179, 0, 0.5)',
            '&:hover': {
              backgroundColor: '#FFCA28',
            },
          },
        },
      ],
    },
    MuiTableCell: {
      styleOverrides: {
        root: {
          borderBottom: `1px solid rgba(53, 230, 255, 0.22)`,
          fontSize: '0.78rem',
          letterSpacing: '0.04em',
        },
        head: {
          fontWeight: 700,
          fontSize: '0.7rem',
          letterSpacing: '0.16em',
          textTransform: 'uppercase',
          color: '#8CF6FF',
          backgroundColor: 'rgba(53, 230, 255, 0.06)',
          textShadow: '0 0 8px rgba(53, 230, 255, 0.65)',
        },
      },
    },
    MuiLinearProgress: {
      styleOverrides: {
        root: {
          height: 8,
          backgroundColor: 'rgba(0, 229, 255, 0.15)',
          border: '1px solid rgba(0, 229, 255, 0.4)',
        },
        bar: {
          boxShadow: '0 0 8px #00E5FF',
        },
      },
    },
  },
});
