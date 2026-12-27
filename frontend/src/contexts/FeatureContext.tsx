'use client';

import React, { createContext, useCallback, useContext, useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';

export interface FeatureToggles {
  internetSearch: boolean;
  autoTasks: boolean;
  meetingMemory: boolean;
  calendarPrep: boolean;
  voiceProfiles: boolean;
  commitmentAlerts: boolean;
  followupEmail: boolean;
  meetingSearch: boolean;
  scoreboard: boolean;
  translation: 'auto' | 'on' | 'off';
}

export const DEFAULT_TOGGLES: FeatureToggles = {
  // Manda nomes ditos na reunião para a internet: só liga por escolha da pessoa.
  internetSearch: false,
  autoTasks: true,
  meetingMemory: true,
  calendarPrep: true,
  voiceProfiles: true,
  commitmentAlerts: true,
  followupEmail: true,
  meetingSearch: true,
  scoreboard: true,
  translation: 'auto',
};

interface FeatureContextValue {
  toggles: FeatureToggles;
  loaded: boolean;
  setToggle: (patch: Partial<FeatureToggles>) => Promise<void>;
}

const FeatureContext = createContext<FeatureContextValue | undefined>(undefined);

export function FeatureProvider({ children }: { children: React.ReactNode }) {
  const [toggles, setToggles] = useState<FeatureToggles>(DEFAULT_TOGGLES);
  const [loaded, setLoaded] = useState(false);
  /** Sem ler o que está salvo, salvar trocaria as escolhas da pessoa pelos padrões. */
  const [readable, setReadable] = useState(false);

  useEffect(() => {
    let cancelled = false;
    invoke<FeatureToggles>('get_feature_toggles')
      .then((loadedToggles) => {
        if (cancelled || !loadedToggles) return;
        setToggles({ ...DEFAULT_TOGGLES, ...loadedToggles });
        setReadable(true);
      })
      .catch((error) => console.error('Falha ao carregar os recursos', error))
      .finally(() => {
        if (!cancelled) setLoaded(true);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  const setToggle = useCallback(async (patch: Partial<FeatureToggles>) => {
    // A primeira leitura pode ter falhado: lê agora, em vez de deixar os recursos travados.
    const known = readable ? toggles : { ...DEFAULT_TOGGLES, ...(await invoke<FeatureToggles>('get_feature_toggles')) };
    const next = { ...known, ...patch };
    setToggles(next);
    try {
      const saved = await invoke<FeatureToggles>('save_feature_toggles', { toggles: next });
      setToggles(saved);
      setReadable(true);
    } catch (error) {
      setToggles(known);
      throw error;
    }
  }, [toggles, readable]);

  return (
    <FeatureContext.Provider value={{ toggles, loaded, setToggle }}>
      {children}
    </FeatureContext.Provider>
  );
}

export function useFeatures() {
  const context = useContext(FeatureContext);
  if (!context) throw new Error('useFeatures must be used within FeatureProvider');
  return context;
}
