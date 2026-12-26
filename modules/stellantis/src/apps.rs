//! What the application of each brand signs in with: public, the same for everyone.

pub struct App {
    /// How the user may write it, without accents.
    pub key: &'static str,
    pub name: &'static str,
    pub host: &'static str,
    pub realm: &'static str,
    /// The address only the application opens.
    pub scheme: &'static str,
    /// Each client, and the languages and countries it serves.
    pub clients: &'static [(&'static str, &'static str, &'static str)],
}

pub const APPS: [App; 5] = [
App{key:"peugeot",name:"Peugeot",host:"https://idpcvs.peugeot.com",realm:"clientsB2CPeugeot",scheme:"mymap",clients:&[("1eebc2d5-5df3-459b-a624-20abfcf82530","T5tP7iS0cO8sC0lA2iE2aR7gK6uE5rF3lJ8pC3nO1pR7tL8vU1","de-AT fr-BE bg-BG fr-CH en-CY cs-CZ de-DE da-DK fr-DZ et-EE es-ES fi-FI fr-FR en-GB fr-GF fr-GP el-GR hr-HR hu-HU en-IE en-IS it-IT fr-LU fr-MA fr-MQ en-MT nl-NL nb-NO"),("4166e1cd-f2c1-4a8b-af4a-889a43ed06bd","bG5vK6vX5xK6gF2pF6mW0sY0xY5vF4kM6nL2eT4uI6bN0bF3tF","lt-LT lv-LV pl-PL pt-PT fr-RE ro-RO sv-SE sl-SI sk-SK fr-TN tr-TR uk-UA"),]},
App{key:"citroen",name:"Citroën",host:"https://idpcvs.citroen.com",realm:"clientsB2CCitroen",scheme:"mymacsdk",clients:&[("5364defc-80e6-447b-bec6-4af8d1542cae","iE0cD8bB0yJ0dS6rO3nN1hI2wU7uA5xR4gP7lD6vM0oH0nS8dN","de-AT fr-BE bg-BG de-CH en-CY cs-CZ de-DE da-DK fr-DZ et-EE es-ES fi-FI fr-FR en-GB fr-GF fr-GP el-GR hr-HR hu-HU en-IE en-IS it-IT"),("49799a4b-f335-4de2-bafb-e198a3f54ef9","bQ8lW3eC8eG7wG0lN7uR6dE2cY4kW1yD8jJ4tT6aA3qJ5cM3dE","lt-LT fr-LU lv-LV fr-MA fr-MQ en-MT fr-NC nl-NL nb-NO pl-PL pt-PT fr-RE ro-RO sr-RS sv-SE sl-SI sk-SK fr-TN tr-TR uk-UA"),]},
App{key:"ds",name:"DS",host:"https://idpcvs.driveds.com",realm:"clientsB2CDS",scheme:"mymdssdk",clients:&[("cbf74ee7-a303-4c3d-aba3-29f5994e2dfa","X6bE6yQ3tH1cG5oA6aW4fS6hK0cR0aK5yN2wE4hP8vL8oW5gU3","de-AT fr-BE bg-BG de-CH cs-CZ de-DE da-DK es-ES fi-FI fr-FR en-GB fr-GF fr-GP el-GR hr-HR hu-HU en-IE it-IT fr-LU fr-MA fr-MQ fr-NC nl-NL nb-NO pl-PL pt-PT"),("ce43f260-dea6-4471-a473-96950d1ccf67","wL5fV7sV5cP1lV2lJ2pR0qS7nL2uU8fI8wF3fE8dA7bX5fT3qU","fr-RE ro-RO sv-SE sl-SI sk-SK fr-TN tr-TR"),]},
App{key:"opel",name:"Opel",host:"https://idpcvs.opel.com",realm:"clientsB2COpel",scheme:"mymopsdk",clients:&[("07364655-93cb-4194-8158-6b035ac2c24c","F2kK7lC5kF5qN7tM0wT8kE3cW1dP0wC5pI6vC0sQ5iP5cN8cJ8","de-AT fr-BE bg-BG fr-CH cs-CZ de-DE da-DK es-ES fi-FI fr-FR fr-GF fr-GP el-GR hr-HR hu-HU en-IE en-IS it-IT fr-LU fr-MQ nl-NL nb-NO pl-PL pt-PT fr-RE ro-RO sv-SE sl-SI sk-SK tr-TR"),("a009239a-ed2a-49f9-9e6f-3f59703d469d","M5yW4sE5qU6pO6jO4vH2qE0qS6gH6lR6cJ6kW1pE5cM6nM7sS0","et-EE lt-LT lv-LV en-MT"),]},
App{key:"vauxhall",name:"Vauxhall",host:"https://idpcvs.vauxhall.co.uk",realm:"clientsB2CVauxhall",scheme:"mymvxsdk",clients:&[("122f3511-4f74-4a0c-bcda-af2f3b2e3a65","N1iY3jO4jI1sF2yS6yJ3rG7xQ4kL4kK1dO3xT5uX6dF3kW8gI6","en-GB"),]},
];
