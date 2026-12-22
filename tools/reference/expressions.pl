# Évalue des formules avec AMC::ScoringEnv.
# Entrée : `X=1;Y=<undef><TAB>formule` par ligne. Sortie : un objet JSON par ligne.
use strict;
use warnings;
no warnings qw(once uninitialized numeric);
use AMC::Basic;
use AMC::ScoringEnv;
use JSON::PP;

my $json = JSON::PP->new->canonical;
while (<STDIN>) {
    chomp;
    my ( $variables, $formula ) = split /\t/, $_, 2;
    my $env = AMC::ScoringEnv->new();
    my %values;
    for ( split /;/, $variables ) {
        my ( $name, $value ) = split /=/, $_, 2;
        $values{$name} = $value eq '<undef>' ? undef : $value;
        $env->set_variable( $name, $values{$name}, 1 );
    }
    my $value;
    { local $SIG{__WARN__} = sub { }; $value = $env->evaluate($formula); }
    print $json->encode(
        {
            variables => \%values,
            formula   => $formula,
            value     => defined($value) ? "$value" : undef,
            error     => $env->n_errors() ? JSON::PP::true : JSON::PP::false,
        }
    ), "\n";
}
