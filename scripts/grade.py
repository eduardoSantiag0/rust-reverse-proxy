"""Correção por etapa; nota indicativa, sem avaliar requisitos manuais."""
import subprocess
import sys
from pathlib import Path
root = Path(__file__).resolve().parents[1]
weights = [10, 15, 15, 10, 15, 10, 10, 5]
score = 0
for i, weight in enumerate(weights, 1):
    print(f'\n=== Passo {i} ({weight/10:g} pontos) ===', flush=True)
    try:
        result = subprocess.run(['cargo', 'test', '--test', f'test{i}', '--', '--test-threads=1'], cwd=root, timeout=90)
        passed = result.returncode == 0
    except subprocess.TimeoutExpired:
        print('Tempo limite excedido.'); passed = False
    except FileNotFoundError:
        sys.exit('Cargo não encontrado; instale Rust estável.')
    if passed: score += weight
    print(f'Passo {i}: {weight/10 if passed else 0:g}/{weight/10:g}', flush=True)
print(f'\nNota automática: {score/10:g}/9 | Passo 9: até 1 ponto manual')
if '--strict' in sys.argv and score != sum(weights): sys.exit(1)
