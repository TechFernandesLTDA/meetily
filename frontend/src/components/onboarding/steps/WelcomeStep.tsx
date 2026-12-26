import React from 'react';
import Image from 'next/image';
import { Lock, Sparkles, Cpu } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { OnboardingContainer } from '../OnboardingContainer';
import { useOnboarding } from '@/contexts/OnboardingContext';

export function WelcomeStep() {
  const { goNext } = useOnboarding();

  const features = [
    {
      icon: Lock,
      title: 'Áudio e transcrições ficam no seu computador',
    },
    {
      icon: Sparkles,
      title: 'Resumo com decisões e tarefas depois de cada reunião',
    },
    {
      icon: Cpu,
      title: 'IA local por padrão; a nuvem só entra se você escolher',
    },
  ];

  return (
    <OnboardingContainer
      title="Boas-vindas ao Meetily Live Plus"
      description="Grave, transcreva e resuma reuniões no seu computador."
      step={1}
      hideProgress={true}
    >
      <div className="flex flex-col items-center space-y-10">
        <Image src="/icon_128x128.png" alt="" width={72} height={72} priority />

        {/* Features Card */}
        <div className="w-full max-w-md bg-card rounded-lg border border-border shadow-sm p-6 space-y-4">
          {features.map((feature, index) => {
            const Icon = feature.icon;
            return (
              <div key={index} className="flex items-start gap-3">
                <div className="flex-shrink-0 mt-0.5">
                  <div className="w-5 h-5 rounded-full bg-muted flex items-center justify-center">
                    <Icon className="w-3 h-3 text-foreground" />
                  </div>
                </div>
                <p className="text-sm text-foreground leading-relaxed">{feature.title}</p>
              </div>
            );
          })}
        </div>

        {/* CTA Section */}
        <div className="w-full max-w-xs space-y-3">
          <Button
            onClick={goNext}
            className="w-full h-11 bg-primary hover:bg-primary/90 text-white"
          >
            Começar
          </Button>
          <p className="text-xs text-center text-muted-foreground">Leva menos de 3 minutos</p>
        </div>
      </div>
    </OnboardingContainer>
  );
}
